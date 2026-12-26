//! The terminal around the password question, in a copy of this test binary
//! with a terminal of its own.

use core::time::Duration;
use std::os::fd::AsFd as _;
use std::sync::Arc;
use std::time::Instant;

use rustix::termios::{LocalModes, tcgetattr};
use tokio::process::Command as Process;
use toolbox_cli::Exit;
use toolbox_plan::protocol::{Mode, Outcome};
use toolbox_pty::{Chunk, PtyCommand, Session};
use toolbox_services::apply::Launcher;
use toolbox_system::AgentError;

use super::{Script, helper, plan, run_with, terminal};
use crate::interrupt::{self, Signal};
use crate::terminal::{Ahead, tty, typed_ahead};

const PATIENCE: Duration = Duration::from_secs(20);

/// Asks as sudo does and, like sudo, gets no chance to clean up when it is
/// killed.
struct Sudo;

impl Launcher for Sudo {
    fn command(&self) -> Process {
        let mut command = Process::new("sh");
        command.args(["-c", "stty -echo -icanon </dev/tty; exec sleep 60"]);
        command
    }

    fn mode(&self) -> Mode {
        Mode::Run
    }
}

/// Something is typed while its agent starts, and must be gone when the
/// question opens.
struct SlowAgent(Arc<Script>);

impl Launcher for SlowAgent {
    fn command(&self) -> Process {
        let tty = tty().unwrap();
        assert_eq!(typed_ahead(tty.as_fd(), Duration::ZERO), Ahead::Nothing);
        self.0.command()
    }

    fn mode(&self) -> Mode {
        Mode::Run
    }

    fn prepare(&self) -> Result<(), Arc<AgentError>> {
        let tty = tty().unwrap();
        assert_eq!(typed_ahead(tty.as_fd(), PATIENCE), Ahead::Typed);
        Ok(())
    }
}

fn modes() -> LocalModes {
    tcgetattr(tty().unwrap()).unwrap().local_modes
}

/// Runs `test` of this module on a terminal on which `typed` is typed.
fn passes_on_a_terminal(test: &str, typed: &str) {
    let copy = PtyCommand::new(std::env::current_exe().unwrap()).args([
        "--exact",
        &format!("apply::tests::echo::{test}"),
        "--ignored",
        "--nocapture",
    ]);

    let mut session = Session::spawn(&copy).unwrap();
    session.input(typed).unwrap();
    let mut seen = String::new();
    let started = Instant::now();
    while !seen.contains("filtered out") {
        assert!(started.elapsed() < PATIENCE, "{seen}");
        if let Ok(Chunk::Text(text)) = session.output().recv_timeout(Duration::from_millis(100)) {
            seen.push_str(&text);
        }
    }

    session.cancel(Instant::now()).unwrap();
    assert!(seen.contains("test result: ok. 1 passed"), "{seen}");
}

#[test]
fn a_signal_at_sudos_question_leaves_the_terminal_as_it_was() {
    passes_on_a_terminal("a_change_at_sudos_question", "");
}

#[test]
fn text_typed_before_the_question_does_not_answer_it() {
    passes_on_a_terminal("a_change_with_a_slow_agent", "early\n");
}

#[test]
#[ignore = "run by text_typed_before_the_question_does_not_answer_it"]
fn a_change_with_a_slow_agent() {
    let agent = Arc::new(SlowAgent(helper(Outcome::Succeeded)));

    let (exit, out) = run_with(agent, plan(), true, &mut terminal(&[]));

    assert_eq!(exit, Exit::Success, "{out}");
}

#[test]
#[ignore = "run by a_signal_at_sudos_question_leaves_the_terminal_as_it_was"]
fn a_change_at_sudos_question() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let presses = interrupt::listen(runtime.handle());
    let before = modes();

    let killed = std::thread::Builder::new()
        .name("kill at the question".to_owned())
        .spawn(move || {
            while modes().contains(LocalModes::ECHO) {
                std::thread::sleep(Duration::from_millis(5));
            }

            presses.signal(Signal::Terminate);
        })
        .unwrap();

    let (exit, out) = run_with(Arc::new(Sudo), plan(), true, &mut terminal(&[]));
    killed.join().unwrap();

    assert_eq!(exit, Exit::Terminated, "{out}");
    assert_eq!(modes(), before);
}

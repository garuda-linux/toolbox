//! The keys at the password question, with a stand-in that treats the terminal
//! and the signals as `pkttyagent` does. The command and its agent are copies
//! of this test binary, started from bash as a person does it.

use core::time::Duration;
use std::fs;
use std::fs::File;
use std::io::{Read as _, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::time::Instant;

use rustix::process::{Signal, getpid, kill_process};
use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};
use tokio::runtime::Runtime;
use tokio::signal::unix::{SignalKind, signal};
use toolbox_pty::{Chunk, PtyCommand, Session};
use toolbox_system::Pkttyagent;

use crate::agent::{AGENT, ended_after};
use crate::runtime::one_worker;
use crate::terminal::tty;

/// The path of the stand-in, set in the copies.
const STAND_IN: &str = "TOOLBOX_COMMANDS_STAND_IN";

const PATIENCE: Duration = Duration::from_secs(20);

/// How late the command hears of a signal, so its agent always comes first.
const LATE: Duration = Duration::from_millis(50);

const PROMPT: &str = "ready> ";

const COMMAND: &str = "a_command_that_asks";

struct Shell {
    session: Session,
    seen: String,
    stand_in: tempfile::TempDir,
}

impl Shell {
    fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("pkttyagent");

        // The harness writes to its output, which is the pipe that tells of
        // the registration.
        let script = format!(
            "#!/bin/sh\nexec {} >/dev/null\n",
            copy("an_agent_that_asks")
        );

        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

        let shell = PtyCommand::new("bash")
            .args(["--norc", "--noprofile", "-i"])
            .env(STAND_IN, &program)
            .env("PS1", PROMPT);

        let mut shell = Self {
            session: Session::spawn(&shell).unwrap(),
            seen: String::new(),
            stand_in: dir,
        };

        shell.read_until(PROMPT);
        shell
    }

    /// Types `line`, a run of the command, up to its question for the password.
    fn ask(&mut self, line: &str) {
        self.press(&format!("{line}\n"));
        self.read_until("Choose identity:");
        self.press("1\n");
        self.read_until("Password:");
    }

    /// The prompt may come back before the agent has died of the signal, and
    /// it would take the next line typed.
    fn wait_for_the_agents_end(&self) {
        let held = File::open(self.stand_in.path().join("pkttyagent")).unwrap();
        let started = Instant::now();
        while held.try_lock().is_err() {
            assert!(started.elapsed() < PATIENCE, "the agent still runs");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn press(&mut self, keys: &str) {
        self.seen.clear();
        self.session.input(keys).unwrap();
    }

    fn read_until(&mut self, wanted: &str) {
        let started = Instant::now();
        while !self.seen.contains(wanted) {
            assert!(
                started.elapsed() < PATIENCE,
                "no {wanted:?} in {}",
                self.seen
            );

            let chunk = self
                .session
                .output()
                .recv_timeout(Duration::from_millis(100));

            if let Ok(Chunk::Text(text)) = chunk {
                self.seen.push_str(&text);
            }
        }
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.session.cancel(Instant::now()).ok();
    }
}

/// A command line that runs `test` of this module.
fn copy(test: &str) -> String {
    let binary = std::env::current_exe().unwrap();
    let binary = binary.display();
    format!("'{binary}' --exact agent::tests::asking::{test} --ignored --nocapture")
}

#[test]
fn the_password_stays_hidden_after_every_ctrl_z_and_fg() {
    let mut shell = Shell::start();
    shell.ask(&copy(COMMAND));

    for _ in 0_u8..2 {
        shell.press("\u{1a}");
        shell.read_until("Stopped");
        shell.read_until(PROMPT);

        // bash names the command it continues.
        shell.press("fg\n");
        shell.read_until("--nocapture");
        std::thread::sleep(LATE * 6);
    }

    shell.press("typed\n");
    shell.read_until("took 6 bytes");

    assert!(!shell.seen.contains("typed"), "{}", shell.seen);
}

/// A script's background job starts with Ctrl+C ignored, and the agent would
/// turn the echo on and keep asking.
#[test]
fn ctrl_c_ends_the_question_also_where_the_shell_ignored_it() {
    let mut shell = Shell::start();
    shell.ask(&format!("(trap '' INT; {})", copy(COMMAND)));

    shell.press("\u{3}");
    shell.read_until(PROMPT);
    shell.wait_for_the_agents_end();
    shell.press("echo code=$?\n");
    shell.read_until("code=130");
}

#[test]
#[ignore = "run by the tests above"]
fn a_command_that_asks() {
    let stand_in = std::env::var_os(STAND_IN).unwrap();
    let runtime = one_worker().unwrap();

    drop(runtime.spawn(async {
        loop {
            std::thread::sleep(LATE);
            tokio::task::yield_now().await;
        }
    }));

    ended_after(runtime.handle(), || {
        AGENT
            .ensure(&Pkttyagent::new(Path::new(&stand_in), PATIENCE), tty)
            .unwrap();
        std::thread::sleep(PATIENCE);
    });
}

#[test]
#[ignore = "run by a_command_that_asks"]
fn an_agent_that_asks() {
    // Released only by the end of this process.
    let running = File::open(std::env::var_os(STAND_IN).unwrap()).unwrap();
    running.lock().unwrap();

    let mut terminal = tty().unwrap();
    let before = tcgetattr(&terminal).unwrap();
    let runtime = Runtime::new().unwrap();
    restore_at_signals(&runtime, terminal.try_clone().unwrap(), before.clone());

    let mut line = [0_u8; 16];
    write!(terminal, "Choose identity: ").unwrap();
    assert!(terminal.read(&mut line).unwrap() > 0);

    let mut quiet = before;
    quiet.local_modes.remove(LocalModes::ECHO);
    tcsetattr(&terminal, OptionalActions::Flush, &quiet).unwrap();
    write!(terminal, "Password:").unwrap();

    let read = terminal.read(&mut line).unwrap();
    writeln!(terminal, "took {read} bytes").unwrap();
}

/// `pkttyagent` puts the terminal back at a signal, then takes its default.
fn restore_at_signals(runtime: &Runtime, terminal: File, before: Termios) {
    let _runtime = runtime.enter();
    let mut stops = signal(SignalKind::from_raw(Signal::TSTP.as_raw())).unwrap();
    let deaf = ignores_interrupts();
    let mut interrupts = signal(SignalKind::interrupt()).unwrap();
    let mut ends = signal(SignalKind::terminate()).unwrap();

    drop(runtime.spawn(async move {
        // Refused once the shell has the terminal back.
        let restore = || tcsetattr(&terminal, OptionalActions::Now, &before).ok();
        let end = || kill_process(getpid(), Signal::KILL).unwrap();
        loop {
            tokio::select! {
                _stop = stops.recv() => {
                    restore();
                    toolbox_pty::suspend().unwrap();
                }
                _interrupt = interrupts.recv() => {
                    restore();
                    if !deaf {
                        end();
                    }
                }
                _end = ends.recv() => {
                    restore();
                    end();
                }
            }
        }
    }));
}

fn ignores_interrupts() -> bool {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let ignored = status
        .lines()
        .find_map(|line| line.strip_prefix("SigIgn:"))
        .unwrap();

    let bit = 1_u64 << (Signal::INT.as_raw() - 1_i32);
    u64::from_str_radix(ignored.trim(), 16).unwrap() & bit != 0
}

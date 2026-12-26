//! A signal while no step runs: the text agent registers, or the password
//! question is open.

use core::time::Duration;
use std::process::Stdio;
use std::sync::Arc;
use std::thread;

use tokio::process::Command as Process;
use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_plan::protocol::{Mode, Outcome};
use toolbox_services::apply::Launcher;
use toolbox_system::AgentError;

use super::{helper, plan, terminal};
use crate::apply::carry_out_steps;
use crate::interrupt::{self, Presses, Signal};
use crate::out::{Out, OutputSettings};

/// When the signal of [`Asked`] comes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    Registration,
    /// A `kill` of the command line alone.
    Password,
    /// Ctrl+C, which the terminal sends to pkexec too.
    PasswordForAll,
}

/// A pkexec that asks, with one SIGTERM at `at`.
struct Asked {
    presses: Arc<Presses>,
    at: At,
    script: &'static str,
}

impl Launcher for Asked {
    fn command(&self) -> Process {
        let mut command = Process::new("sh");
        command.arg("-c").arg(self.script).stdin(Stdio::null());

        match self.at {
            At::Registration => panic!("the password question opened after the signal"),
            At::PasswordForAll => self.presses.signal(Signal::Terminate),
            At::Password => {
                let presses = Arc::clone(&self.presses);
                drop(
                    thread::Builder::new()
                        .spawn(move || {
                            thread::sleep(Duration::from_millis(300));
                            presses.signal(Signal::Terminate);
                        })
                        .unwrap(),
                );
            }
        }

        command
    }

    fn mode(&self) -> Mode {
        Mode::Run
    }

    fn prepare(&self) -> Result<(), Arc<AgentError>> {
        if self.at == At::Registration {
            self.presses.signal(Signal::Terminate);
            return Err(Arc::new(AgentError::Stopped));
        }

        Ok(())
    }

    fn fallback(&self) -> Option<Arc<dyn Launcher>> {
        Some(helper(Outcome::Succeeded))
    }
}

fn stopped(at: At, script: &'static str, json: bool) -> (Exit, String, String) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let launcher = Asked {
        presses: interrupt::listen(runtime.handle()),
        at,
        script,
    };

    let (mut out, mut errors) = (Vec::new(), Vec::new());

    // Without the lock of `carry_out`, as in `cancel.rs`.
    let ended = carry_out_steps(
        plan(),
        Confirm {
            yes: true,
            dry_run: false,
            json,
        },
        runtime.handle(),
        Arc::new(launcher),
        &mut terminal(&[]),
        &mut Out::new(&mut out, OutputSettings::default()).with_errors(&mut errors),
        || {},
    );

    let text = |bytes| String::from_utf8(bytes).unwrap();
    (ended.exit, text(out), text(errors))
}

fn assert_quietly_cancelled((exit, out, errors): (Exit, String, String)) {
    assert_eq!(exit, Exit::Terminated, "{out}");
    assert_eq!(errors, "", "{out}");
    assert!(out.contains("○ Refresh the keyring  not run"), "{out}");
    assert!(out.ends_with("\n◆ Cancelled · 0 of 1 step\n"), "{out}");
}

#[test]
fn a_signal_before_the_password_question_keeps_it_from_opening() {
    assert_quietly_cancelled(stopped(At::Registration, "", false));
}

#[test]
fn json_lines_end_after_a_signal_before_the_password_question() {
    let (exit, out, _) = stopped(At::Registration, "", true);

    assert_eq!(exit, Exit::Terminated, "{out}");
    let rest: Vec<&str> = out.lines().skip(1).collect();
    assert_eq!(rest, [r#"{"schema":1,"event":"done","ok":false}"#]);
}

/// The stand-in would ask for a minute.
#[test]
fn a_kill_at_the_password_question_closes_it() {
    assert_quietly_cancelled(stopped(At::Password, "exec sleep 60", false));
}

#[test]
fn ctrl_c_that_ended_pkexec_blames_no_helper() {
    assert_quietly_cancelled(stopped(At::PasswordForAll, "kill -INT $$", false));
}

/// The text agent ends on the same Ctrl+C, and pkexec may see that first.
#[test]
fn ctrl_c_that_ended_the_agent_asks_no_second_time_through_sudo() {
    let script =
        "echo 'Error executing command as another user: No authentication agent found.' >&2
exit 127";

    assert_quietly_cancelled(stopped(At::PasswordForAll, script, false));
}

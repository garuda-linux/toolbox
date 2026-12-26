use core::time::Duration;
use std::time::Instant;

use toolbox_plan::procedure::{Command, Program};
use toolbox_plan::protocol::{Event, Failure, Outcome};
use toolbox_plan::{Password, SecretInput, StepId, UserName};

use super::{FEED_DEADLINE, report, run};
use crate::capture::{CaptureError, Exited};
use crate::pty_runner::Environment;
use crate::test_support::printed;

const SECRET: &str = "correct horse battery staple";
const SHELL: &str = "/bin/sh";

fn input() -> SecretInput {
    Password::new(SECRET.to_owned())
        .unwrap()
        .chpasswd_input(&UserName::new("ada").unwrap())
}

fn chpasswd() -> Command {
    Command::new(Program::Chpasswd)
}

fn fed(script: &str, args: &[&str]) -> Exited {
    let command = chpasswd().args(["-c", script]).args(args.iter().copied());

    run(SHELL, &command, Environment::Clean, &input(), FEED_DEADLINE).unwrap()
}

#[test]
fn the_program_reads_the_secret_from_its_standard_input() {
    let output = fed(
        "read -r line; test \"$line\" = \"$1\"",
        &["sh", &format!("ada:{SECRET}")],
    );

    assert!(output.status.success());
}

#[test]
fn the_secret_is_in_no_argument_and_no_variable() {
    let output = fed("echo \"$@\"; set", &["sh", "seen"]);
    let printed = String::from_utf8_lossy(&output.output);

    assert!(printed.contains("seen"));
    assert!(!printed.contains(SECRET), "{printed}");
    assert!(printed.contains("LANG='C.UTF-8'") || printed.contains("LANG=C.UTF-8"));
    assert!(!printed.contains("HOME="), "the environment is not clean");
}

#[test]
fn a_program_that_echoes_its_input_is_scrubbed() {
    let mut events: Vec<Event> = Vec::new();
    let step = StepId::new(4);
    let output = fed(
        "read -r line; echo \"$line\"; echo \"bad line: $line\" >&2; exit 3",
        &[],
    );

    assert!(String::from_utf8_lossy(&output.output).contains(SECRET));

    let outcome = report(
        step,
        &chpasswd(),
        FEED_DEADLINE,
        Ok(output),
        &input(),
        &mut events,
    );

    assert_eq!(
        outcome,
        Outcome::Failed {
            cause: Failure::ExitCode { code: 3_i32 },
            cleanup_failed: Vec::new()
        }
    );
    assert_eq!(
        events,
        [Event::Output {
            step,
            data: "ada:<redacted>\r\nbad line: ada:<redacted>\r\n".to_owned()
        }]
    );
}

#[test]
fn a_quiet_success_reports_nothing() {
    let mut events: Vec<Event> = Vec::new();
    let output = fed("read -r line", &[]);

    assert_eq!(
        report(
            StepId::new(1),
            &chpasswd(),
            FEED_DEADLINE,
            Ok(output),
            &input(),
            &mut events
        ),
        Outcome::Succeeded
    );
    assert_eq!(events, Vec::new());
}

#[test]
fn a_missing_program_fails_the_step_without_the_secret() {
    let mut events: Vec<Event> = Vec::new();
    let result = run(
        "/nonexistent/program",
        &chpasswd(),
        Environment::Clean,
        &input(),
        FEED_DEADLINE,
    );

    assert!(result.is_err());
    assert!(matches!(
        report(
            StepId::new(1),
            &chpasswd(),
            FEED_DEADLINE,
            result,
            &input(),
            &mut events
        ),
        Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: _
        }
    ));
    assert!(printed(&events).contains("/usr/bin/chpasswd is not installed"));
    assert!(!format!("{events:?}").contains(SECRET));
}

#[test]
fn a_program_that_never_ends_is_killed_at_the_deadline() {
    let mut events: Vec<Event> = Vec::new();
    let step = StepId::new(6);
    let started = Instant::now();

    // Loops, since the clean `PATH` has no `sleep` everywhere. The one in
    // the background keeps the pipes open after the shell is gone.
    let script = "read -r line; echo \"$line\"; (while :; do :; done) & while :; do :; done";
    let command = chpasswd().args(["-c", script]);
    let result = run(
        SHELL,
        &command,
        Environment::Clean,
        &input(),
        Duration::from_secs(1),
    );

    assert!(started.elapsed() < Duration::from_secs(20));
    assert!(matches!(result, Err(CaptureError::TimedOut)), "{result:?}");
    assert_eq!(
        report(
            step,
            &chpasswd(),
            Duration::from_secs(1),
            result,
            &input(),
            &mut events
        ),
        Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: Vec::new()
        }
    );
    assert_eq!(
        events,
        [Event::Output {
            step,
            data: "chpasswd: it did not end within 1 seconds and was stopped\r\n".to_owned()
        }]
    );
}

/// The shell is gone but its background loop keeps the pipes open: the
/// step still ends at the deadline instead of waiting for the last byte.
#[test]
fn a_program_whose_children_outlive_it_is_stopped_at_the_deadline() {
    let command = chpasswd().args(["-c", "echo started; (while :; do :; done) &"]);

    let result = run(
        SHELL,
        &command,
        Environment::Clean,
        &input(),
        Duration::from_millis(300),
    );

    assert!(matches!(result, Err(CaptureError::TimedOut)), "{result:?}");
}

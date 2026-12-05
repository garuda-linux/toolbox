//! The caller's uid in the variable a command names for it, and in no
//! other command.

use std::path::Path;

use toolbox_plan::procedure::{Command, Program};
use toolbox_plan::{Caller, StepId};
use toolbox_pty::{DEFAULT_SIZE, Session};

use super::runner_with;
use crate::pty_runner::{Environment, pty_command};
use crate::test_support::printed;

/// What `/bin/sh` prints for `command`'s arguments, started as the runner
/// starts a program for `caller`.
fn printed_for(command: &Command, caller: Option<Caller>) -> String {
    let (mut runner, _app) = runner_with(Vec::new());
    let pty = pty_command(
        Path::new("/bin/sh"),
        command,
        DEFAULT_SIZE,
        Environment::Clean,
        caller,
    );

    let mut session = Session::spawn(&pty).unwrap();
    let mut events = Vec::new();
    runner
        .pump(StepId::new(1), &mut session, &mut events)
        .unwrap();

    printed(&events)
}

#[test]
fn the_caller_uid_reaches_the_variable_its_command_names() {
    let echo = Command::new(Program::GarudaUpdate)
        .args(["-c", "echo \"uid=$PKEXEC_UID.\""])
        .caller_uid_in("PKEXEC_UID");

    assert!(printed_for(&echo, Caller::new(1000)).contains("uid=1000."));
    assert!(printed_for(&echo, None).contains("uid=."));
}

#[test]
fn a_command_that_names_no_variable_learns_no_uid() {
    let echo = Command::new(Program::GarudaUpdate).args(["-c", "echo \"uid=$PKEXEC_UID.\""]);

    assert!(printed_for(&echo, Caller::new(1000)).contains("uid=."));
}

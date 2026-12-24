//! The variables the helper fills from outside the request: the caller's
//! uid and the system language, each only in a command that names it.

use std::path::Path;

use toolbox_plan::procedure::{Command, Program};
use toolbox_plan::{Caller, LocaleName, StepId};
use toolbox_pty::{DEFAULT_SIZE, Session};

use super::runner_with;
use crate::pty_runner::Environment;
use crate::pty_runner::program::{filled, pty_command};
use crate::test_support::printed;

/// What `/bin/sh` prints for `command`'s arguments, started as the runner
/// starts a program for `caller` on a system whose language is `lang`.
fn printed_for(command: &Command, caller: Option<Caller>, lang: Option<&str>) -> String {
    let (mut runner, _app) = runner_with(Vec::new());
    let system_lang = || lang.map(|lang| LocaleName::new(lang).unwrap());
    let pty = pty_command(
        Path::new("/bin/sh"),
        command,
        DEFAULT_SIZE,
        Environment::Clean,
        &filled(command, caller, system_lang),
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

    assert!(printed_for(&echo, Caller::new(1000), None).contains("uid=1000."));
    assert!(printed_for(&echo, None, None).contains("uid=."));
}

#[test]
fn a_command_that_names_no_variable_learns_no_uid() {
    let echo = Command::new(Program::GarudaUpdate).args(["-c", "echo \"uid=$PKEXEC_UID.\""]);

    assert!(printed_for(&echo, Caller::new(1000), None).contains("uid=."));
}

#[test]
fn the_system_language_reaches_only_a_command_that_takes_it() {
    let echo = Command::new(Program::GrubMkconfig).args(["-c", "echo \"lang=$LANG.\""]);
    let taking = echo.clone().system_lang();

    assert!(printed_for(&taking, None, Some("en_GB.UTF-8")).contains("lang=en_GB.UTF-8."));
    assert!(printed_for(&taking, None, None).contains("lang=C.UTF-8."));
    assert!(printed_for(&echo, None, Some("en_GB.UTF-8")).contains("lang=C.UTF-8."));
}

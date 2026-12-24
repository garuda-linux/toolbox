//! A cancel and the program's end read in one pass.

use core::time::Duration;
use std::sync::mpsc::channel;

use toolbox_plan::StepId;
use toolbox_plan::procedure::Program;
use toolbox_plan::protocol::{Answer, Event, Failure, Outcome};
use toolbox_pty::{Exit, PtyCommand};

use crate::pty_runner::program::{Cancel, after, left_running};
use crate::pty_runner::{Environment, PtyRunner};
use crate::test_support::{answer_after, printed};

#[test]
fn a_cancel_while_the_program_runs_cancels_its_step() {
    let (app, answers) = channel();
    let mut runner = PtyRunner::new(answers, Environment::Clean);
    let canceller = answer_after(app, Duration::from_millis(200), Answer::Cancel);

    let outcome = runner.spawn_pty(
        StepId::new(1),
        &"sh",
        &PtyCommand::new("/bin/sh").args(["-c", "read -r line"]),
        &mut Vec::new(),
    );

    canceller.join().unwrap();

    assert_eq!(outcome, Outcome::Cancelled);
}

/// pacman ends a transaction it was interrupted in with exit code 0 and
/// `transaction interrupted` in its log.
#[test]
fn a_program_that_ends_well_on_the_cancel_is_cancelled() {
    let (app, answers) = channel();
    let mut runner = PtyRunner::new(answers, Environment::Clean);
    let canceller = answer_after(app, Duration::from_millis(200), Answer::Cancel);

    let outcome = runner.spawn_pty(
        StepId::new(1),
        &"sh",
        &PtyCommand::new("/bin/sh").args(["-c", "trap 'exit 0' INT; while :; do sleep 0.05; done"]),
        &mut Vec::new(),
    );

    canceller.join().unwrap();

    assert_eq!(outcome, Outcome::Cancelled);
}

fn outcome(exit: Exit, cancel: Cancel) -> (Outcome, Vec<Event>) {
    let mut events = Vec::new();
    let outcome = after(StepId::new(1), exit, cancel, &mut events);

    (outcome, events)
}

#[test]
fn a_program_that_finished_before_the_cancel_succeeded() {
    let (outcome, events) = outcome(Exit::Code(0), Cancel::Late);

    assert_eq!(outcome, Outcome::Succeeded);
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Output { step: _, data } if data.contains("after the program had finished")
    )));
}

#[test]
fn an_editor_closed_before_the_cancel_is_cancelled() {
    assert_eq!(Cancel::Late.of(Program::Micro), Cancel::Came);
    assert_eq!(Cancel::Late.of(Program::Pacman), Cancel::Late);
    assert_eq!(Cancel::Absent.of(Program::Micro), Cancel::Absent);
}

#[test]
fn a_program_that_failed_while_cancelled_is_cancelled() {
    assert_eq!(outcome(Exit::Code(1), Cancel::Came).0, Outcome::Cancelled);
}

#[test]
fn without_a_cancel_the_exit_decides_and_nothing_is_said() {
    let (outcome_ok, said) = outcome(Exit::Code(0), Cancel::Absent);

    assert_eq!(outcome_ok, Outcome::Succeeded);
    assert_eq!(said, Vec::new());
    assert!(matches!(
        outcome(Exit::Code(2), Cancel::Absent).0,
        Outcome::Failed {
            cause: Failure::ExitCode { code: 2_i32 },
            cleanup_failed: _
        }
    ));
}

#[test]
fn a_cancelled_systemctl_says_that_systemd_may_go_on() {
    let mut events = Vec::new();
    let outcome = left_running(
        StepId::new(1),
        Program::Systemctl,
        Outcome::Cancelled,
        &mut events,
    );

    assert_eq!(outcome, Outcome::Cancelled);
    assert!(
        printed(&events).contains("systemd may still carry out the job"),
        "{events:?}"
    );
}

#[test]
fn other_programs_and_ends_say_nothing_more() {
    let mut events = Vec::new();

    left_running(
        StepId::new(1),
        Program::Pacman,
        Outcome::Cancelled,
        &mut events,
    );
    left_running(
        StepId::new(1),
        Program::Systemctl,
        Outcome::Succeeded,
        &mut events,
    );

    assert_eq!(events, Vec::new());
}

//! A cancel and the program's end read in one pass.

use core::time::Duration;
use std::sync::mpsc::channel;

use toolbox_plan::StepId;
use toolbox_plan::protocol::{Answer, Event, Failure, Outcome};
use toolbox_pty::{Exit, PtyCommand};

use crate::pty_runner::program::Cancel;
use crate::pty_runner::{Environment, PtyRunner, after};
use crate::test_support::answer_after;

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

fn outcome(exit: Exit, cancel: Cancel) -> (Outcome, Vec<Event>) {
    let mut events = Vec::new();
    let outcome = after(StepId::new(1), exit, cancel, &mut events);

    (outcome, events)
}

#[test]
fn a_program_that_finished_before_the_cancel_succeeded() {
    let (outcome, events) = outcome(Exit::Code(0), Cancel::Came);

    assert_eq!(outcome, Outcome::Succeeded);
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Output { step: _, data } if data.contains("after the program had finished")
    )));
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

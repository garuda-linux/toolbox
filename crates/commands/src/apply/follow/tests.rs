use core::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use toolbox_cli::Exit;
use toolbox_cli::output::{Paint, Style};
use toolbox_plan::StepId;
use toolbox_plan::protocol::{Event, Mode, Outcome};
use toolbox_services::apply::{ApplyHandle, HelperFault, PlanId, Problem, Report};
use toolbox_services::waking::Wake;

use super::follow;
use crate::apply::Running;
use crate::apply::gate::Gate;
use crate::apply::look::Look;
use crate::apply::show::Show;
use crate::interrupt::{Presses, Stopper};
use crate::out::{Out, OutputSettings};

/// The service went away: no `PlanFinished` came after the problem.
#[test]
fn held_errors_show_when_the_reports_stop_before_the_plan_ends() {
    let reports = vec![
        Report::PlanStarted {
            plan: PlanId::new(1),
            steps: Vec::new(),
        },
        Report::Problem(Problem::HelperFailed(HelperFault::Lost(String::new()))),
    ];

    let (_, errors) = followed(reports, Vec::new());

    assert!(
        errors.starts_with("error: the helper ended before the change was done"),
        "{errors:?}"
    );
}

/// What `follow` ends with and prints on standard error for `reports`,
/// with no signal at the command line.
fn followed(reports: Vec<Report>, at_once: Vec<StepId>) -> (Exit, String) {
    followed_once(AtomicBool::new(false), reports, at_once)
}

/// [`followed`], `stopped` as Ctrl+C at a password question leaves it.
fn followed_once(
    stopped: AtomicBool,
    reports: Vec<Report>,
    at_once: Vec<StepId>,
) -> (Exit, String) {
    let (sender, service) = ApplyHandle::feeding(Wake::none());
    for report in reports {
        sender.send(report);
    }

    drop(sender);

    let run = Running {
        service,
        gate: Gate::default(),
        stopped,
        at_once,
        resized: crossbeam_channel::never(),
    };

    let look = Look::Text(Box::new(Show::new(
        Paint::new(Style::Plain),
        Mode::Run,
        Box::new(Instant::now),
    )));

    let (mut out, mut errors) = (Vec::new(), Vec::new());
    let ended = follow(
        &run,
        &mut Stopper::new(Arc::new(Presses::default())),
        look,
        false,
        &mut Out::new(&mut out, OutputSettings::default()).with_errors(&mut errors),
    );

    (ended.exit, String::from_utf8(errors).unwrap())
}

fn cancelled_run() -> Vec<Report> {
    vec![
        Report::PlanStarted {
            plan: PlanId::new(1),
            steps: Vec::new(),
        },
        Report::Step(Event::Finished {
            step: StepId::new(1),
            outcome: Outcome::Cancelled,
        }),
        Report::PlanFinished { succeeded: false },
    ]
}

/// A SIGTERM that reached the helper alone stops it: nobody here asked.
#[test]
fn a_step_cancelled_without_a_signal_here_is_a_failure() {
    let (exit, errors) = followed(cancelled_run(), Vec::new());

    assert_eq!(exit, Exit::Failure);
    assert!(
        errors.starts_with("error: the helper ended before the change was done"),
        "{errors:?}"
    );
}

/// No to the AUR review's question cancels its step.
#[test]
fn a_review_cancelled_without_a_signal_was_answered_no() {
    let (exit, errors) = followed(cancelled_run(), vec![StepId::new(1)]);

    assert_eq!(exit, Exit::Declined);
    assert_eq!(errors, "");
}

/// The helper waits at the install step and cancels that step after the
/// review, and nobody stopped it either.
#[test]
fn the_steps_a_declined_review_keeps_from_running_do_not_count() {
    let mut reports = cancelled_run();
    reports.insert(
        2,
        Report::Step(Event::Finished {
            step: StepId::new(3),
            outcome: Outcome::Cancelled,
        }),
    );

    let (exit, errors) = followed(reports, vec![StepId::new(1)]);

    assert_eq!(exit, Exit::Declined);
    assert_eq!(errors, "");
}

#[test]
fn ctrl_c_at_a_steps_password_question_is_a_stop() {
    for at_once in [Vec::new(), vec![StepId::new(1)]] {
        let (exit, errors) = followed_once(AtomicBool::new(true), cancelled_run(), at_once);

        assert_eq!(exit, Exit::Interrupted);
        assert_eq!(errors, "");
    }
}

/// The last step ended well, so nothing was left to stop.
#[test]
fn ctrl_c_at_a_password_question_of_a_run_that_ends_well_changes_nothing() {
    let done = vec![Report::PlanFinished { succeeded: true }];

    let (exit, _) = followed_once(AtomicBool::new(true), done, Vec::new());

    assert_eq!(exit, Exit::Success);
}

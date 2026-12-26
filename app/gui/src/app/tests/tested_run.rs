//! A queue run that changed less than was asked is told in the Console's
//! words.

use egui_kittest::kittest::Queryable as _;
use toolbox_plan::protocol::{Event, Mode, Outcome};
use toolbox_plan::{Plan, RootAction, StepId};
use toolbox_system::testing::notify::Recorder;

use super::{failed, finished, launch, package_step};
use crate::app::{SessionPorts, Setup};
use crate::apply::{ApplyHandle, PlanId, Report};
use crate::waking::Wake;

/// The words outside the hidden Console after a run whose steps ended as
/// `outcomes`, and the summary and body of the notification.
fn told(mode: Mode, outcomes: &[Outcome], words: &str) -> (bool, String, String) {
    let (notifier, shown) = Recorder::pair();
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        apply: Some(apply),
        mode,
        session: SessionPorts {
            notifier: Some(notifier),
            ..SessionPorts::default()
        },
        ..Setup::default()
    });

    let plan = Plan::root(RootAction::RefreshKeyring);
    harness.state_mut().run_at_once(plan).unwrap();

    let steps = || (1..).map(StepId::new).zip(outcomes);
    reports.send(Report::PlanStarted {
        plan: PlanId::new(1),
        steps: steps().map(|(id, _)| package_step(id)).collect(),
    });
    harness.run_steps(10);
    harness.state_mut().state.console_open = false;
    harness.input_mut().focused = false;
    harness.run_steps(40);

    for (step, outcome) in steps() {
        reports.send(Report::Step(Event::Started { step }));
        reports.send(Report::Step(Event::Finished {
            step,
            outcome: outcome.clone(),
        }));
    }

    let succeeded = outcomes
        .iter()
        .all(|outcome| matches!(outcome, Outcome::Succeeded | Outcome::Skipped));

    reports.send(finished(succeeded));
    harness.run_steps(10);

    let notification = shown.try_recv().unwrap();
    let toast = harness.query_by_label(words).is_some();
    (toast, notification.summary, notification.body)
}

#[test]
fn a_run_nobody_watched_says_what_it_left_as_it_was() {
    for (mode, outcomes, words) in [
        (
            Mode::DryRun,
            &[Outcome::Skipped][..],
            "Test mode: nothing was changed",
        ),
        (Mode::Run, &[Outcome::Skipped], "Nothing needed to change"),
        (
            Mode::Run,
            &[Outcome::Succeeded, Outcome::Skipped],
            "Applied, 1 step had nothing to do",
        ),
    ] {
        let (toast, summary, body) = told(mode, outcomes, words);

        assert_eq!((summary.as_str(), body.as_str()), (words, ""));
        assert!(toast, "the toast words it otherwise: {words}");
    }
}

#[test]
fn a_run_whose_every_step_had_work_is_called_applied() {
    let (toast, summary, _) = told(
        Mode::Run,
        &[Outcome::Succeeded],
        "Your changes were applied.",
    );

    assert_eq!(summary, "Changes applied");
    assert!(toast, "the toast words it otherwise");
}

#[test]
fn a_failed_test_run_is_still_a_failure() {
    let (toast, summary, _) = told(
        Mode::DryRun,
        &[failed()],
        "A step failed. Open the Console to see what happened.",
    );

    assert_eq!(summary, "Changes failed");
    assert!(toast, "the toast words it otherwise");
}

#[test]
fn a_run_the_user_stopped_is_no_failure() {
    let words = "Stopped, not all changes were applied";
    let (toast, summary, body) = told(Mode::Run, &[Outcome::Cancelled], words);

    assert_eq!((summary.as_str(), body.as_str()), (words, ""));
    assert!(toast, "the toast words it otherwise");
}

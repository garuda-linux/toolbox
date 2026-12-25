//! A run of the queue the user stopped is told as stopped, not as failed.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_plan::StepId;
use toolbox_plan::protocol::{Event, Outcome};

use super::{failed, finished, launch, package_step};
use crate::app::{App, Setup};
use crate::apply::{ApplyHandle, PlanId, Report};
use crate::waking::Wake;

const STOPPED: &str = "Stopped, not all changes were applied";
const FIRST: StepId = StepId::new(1);
const SECOND: StepId = StepId::new(2);

/// A run of two steps that ended early after `events`.
fn ended(events: &[Event]) -> Harness<'static, App> {
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        apply: Some(apply),
        ..Setup::default()
    });

    harness.state_mut().state.console_open = true;
    reports.send(Report::PlanStarted {
        plan: PlanId::new(1),
        steps: [FIRST, SECOND].map(package_step).to_vec(),
    });

    for event in events {
        reports.send(Report::Step(event.clone()));
    }

    reports.send(finished(false));
    harness.run_steps(10);
    harness
}

const fn step_ended(step: StepId, outcome: Outcome) -> Event {
    Event::Finished { step, outcome }
}

#[test]
fn a_stop_in_a_step_or_before_one_is_no_failure() {
    let in_a_step = [
        Event::Started { step: FIRST },
        step_ended(FIRST, Outcome::Cancelled),
    ];

    let before_one = [
        Event::Started { step: FIRST },
        step_ended(FIRST, Outcome::Succeeded),
        step_ended(SECOND, Outcome::Cancelled),
    ];

    for events in [&in_a_step[..], &before_one[..]] {
        let harness = ended(events);

        assert!(harness.query_by_label(STOPPED).is_some(), "{events:?}");
    }
}

#[test]
fn a_step_that_failed_before_the_stop_still_fails_the_run() {
    let events = [
        Event::Started { step: FIRST },
        step_ended(FIRST, failed()),
        step_ended(SECOND, Outcome::Cancelled),
    ];

    let harness = ended(&events);

    let failure = harness.query_by_label("The changes could not be applied");
    assert!(failure.is_some());
}

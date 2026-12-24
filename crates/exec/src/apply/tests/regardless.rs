use std::collections::VecDeque;

use toolbox_plan::protocol::{Failure, Mode, Outcome};
use toolbox_plan::{RootAction, StepId, TargetList, UnitName};

use super::{FakeRunner, finished, request, run};

const FAILED: Outcome = Outcome::Failed {
    cause: Failure::Unknown,
    cleanup_failed: Vec::new(),
};

/// Three units, enabled with `outcomes`. The outcome of the step and what
/// ran.
fn enabled(outcomes: impl Into<VecDeque<Outcome>>) -> (Outcome, Vec<String>) {
    let mut runner = FakeRunner {
        outcomes: outcomes.into(),
        ..FakeRunner::default()
    };

    let units = ["a.service", "gone.service", "z.service"].map(|name| UnitName::new(name).unwrap());
    let action = RootAction::EnableUnits {
        units: TargetList::new(units.to_vec()).unwrap(),
    };

    let mut events = Vec::new();
    run(&request(Mode::Run, vec![action]), &mut runner, &mut events);

    let [(step, outcome)] = &finished(&events)[..] else {
        panic!("one step ends: {events:?}");
    };

    assert_eq!(*step, StepId::new(1));
    (outcome.clone(), runner.ran)
}

#[test]
fn a_unit_that_fails_does_not_keep_the_others_from_being_enabled() {
    let (outcome, ran) = enabled([Outcome::Succeeded, FAILED]);

    assert_eq!(outcome, FAILED);
    assert_eq!(
        ran,
        [
            "systemctl enable --now -- a.service",
            "systemctl enable --now -- gone.service",
            "systemctl enable --now -- z.service",
        ]
    );
}

#[test]
fn a_cancel_ends_the_step_also_after_a_failure() {
    let (outcome, ran) = enabled([FAILED, Outcome::Cancelled]);

    assert_eq!(outcome, FAILED);
    assert_eq!(ran.len(), 2, "{ran:?}");
}

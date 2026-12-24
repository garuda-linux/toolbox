use toolbox_cli::Exit;
use toolbox_core::StepEnd;
use toolbox_plan::StepId;

use crate::apply::Ended;

/// The step failed before pkexec could not ask, and sudo's try ended before
/// its turn came.
#[test]
fn a_step_that_failed_in_the_first_try_did_not_never_run() {
    let step = StepId::new(1);
    let first = Ended {
        started: vec![step],
        ..Ended::early(Exit::Refused)
    };

    assert_eq!(
        Ended::early(Exit::Refused).after(first).end_of(step),
        StepEnd::Badly
    );
}

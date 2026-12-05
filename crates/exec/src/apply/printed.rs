//! [`Invocation::RunUnlessPrinted`](toolbox_plan::procedure::Invocation):
//! a program that ends with 0 but says in its output that it did not do
//! its work.

use toolbox_plan::StepId;
use toolbox_plan::procedure::{Command, PrintedFailure};
use toolbox_plan::protocol::{Failure, Outcome};

use super::watch::Watch;
use super::{EventSink, Runner};
use crate::report::note;

pub(super) fn run(
    step: StepId,
    command: &Command,
    failure: PrintedFailure,
    runner: &mut dyn Runner,
    sink: &mut dyn EventSink,
) -> Outcome {
    let mut watch = Watch::new(sink, Some(failure.marker));
    let outcome = runner.run(step, command, &mut watch);
    let said = watch.seen();

    match outcome {
        Outcome::Succeeded if said => {
            let failed = Outcome::Failed {
                cause: Failure::Unknown,
                cleanup_failed: Vec::new(),
            };

            note(step, sink, failure.means, failed)
        }
        Outcome::Succeeded
        | Outcome::Skipped
        | Outcome::Cancelled
        | Outcome::Failed {
            cause: _,
            cleanup_failed: _,
        } => outcome,
    }
}

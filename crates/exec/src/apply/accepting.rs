//! [`Invocation::RunAccepting`](toolbox_plan::procedure::Invocation):
//! an exit code that ends the part well, unless the output shows the
//! program crashed with it.

use toolbox_plan::StepId;
use toolbox_plan::procedure::{Accepted, Command};
use toolbox_plan::protocol::{Failure, Outcome};

use super::watch::Watch;
use super::{EventSink, Runner};
use crate::report::note;

pub(super) fn run(
    step: StepId,
    command: &Command,
    accepted: Accepted,
    runner: &mut dyn Runner,
    sink: &mut dyn EventSink,
) -> Outcome {
    let mut watch = Watch::new(sink, accepted.unless_printed);
    let outcome = runner.run(step, command, &mut watch);
    let crashed = watch.seen();

    match outcome {
        Outcome::Failed {
            cause: Failure::ExitCode { code },
            cleanup_failed: _,
        } if code == accepted.code && !crashed => {
            note(step, sink, accepted.means, Outcome::Succeeded)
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

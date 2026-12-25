use std::path::Path;

use toolbox_plan::StepId;
use toolbox_plan::protocol::Outcome;

use super::{EventSink, Runner};
use crate::merge;
use crate::report::note;

/// The backup folder keeps every merged file, so a snapper that is missing
/// or broken does not hold up the merges.
pub(super) fn before_merges(
    root: &Path,
    step: StepId,
    runner: &mut dyn Runner,
    sink: &mut dyn EventSink,
) -> Outcome {
    let Some(command) = merge::snapshot(root) else {
        return note(
            step,
            sink,
            "snapper has no configuration of /, so the previous versions are kept in the backup folder only",
            Outcome::Skipped,
        );
    };

    let outcome = runner.run(step, &command, sink);
    if matches!(
        outcome,
        Outcome::Succeeded | Outcome::Skipped | Outcome::Cancelled
    ) {
        return outcome;
    }

    note(
        step,
        sink,
        "Warning: snapper failed, so no snapshot was made. The merges go on, and the previous versions are kept in the backup folder.",
        Outcome::Skipped,
    )
}

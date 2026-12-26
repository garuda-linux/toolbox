//! The two sides of a toggle domain, what goes off and what comes on.

use toolbox_plan::{PlannedAction, TargetList, Toggle};

use super::{batch, split, staged};
use crate::domain::{Stage, Staged};

/// One side of a toggle domain: the stage it runs at and the action its
/// items become.
pub(super) struct Side<A>(pub Stage, pub A);

/// The batches of a toggle domain: what goes off, then what comes on,
/// each as one action at its own stage.
pub(super) fn on_off<T, Off, On>(
    changes: &[(&T, &Toggle)],
    Side(off_stage, off): Side<Off>,
    Side(on_stage, on): Side<On>,
) -> Vec<Staged>
where
    T: Clone + Ord,
    Off: FnOnce(TargetList<T>) -> PlannedAction,
    On: FnOnce(TargetList<T>) -> PlannedAction,
{
    let (switched_on, switched_off) = split(changes);

    staged([
        batch(off_stage, switched_off, off),
        batch(on_stage, switched_on, on),
    ])
}

use toolbox_catalog::{Requires, ToggleCatalog, ToggleEntry};
use toolbox_plan::EntryId;

use super::{is_met, shown_on};
use crate::{ChangeSet, Snapshot};

/// What `entry` still waits for: the switches it requires that are off,
/// [`Requires::Nothing`] when its requirement holds. Every switch of an
/// unmet `any` requirement is off, and each of them would do.
pub fn unmet(
    catalog: &ToggleCatalog,
    entry: &ToggleEntry,
    snapshot: &Snapshot,
    changes: &ChangeSet,
) -> Requires {
    if is_met(catalog, entry, snapshot, changes) {
        return Requires::Nothing;
    }

    let off = |ids: &[EntryId]| -> Vec<EntryId> {
        ids.iter()
            .filter(|id| {
                !catalog
                    .entry(id)
                    .is_some_and(|required| shown_on(required, snapshot, changes))
            })
            .cloned()
            .collect()
    };

    match entry.requires() {
        Requires::Nothing => Requires::Nothing,
        Requires::All(ids) => Requires::All(off(ids)),
        Requires::Any(ids) => Requires::Any(off(ids)),
    }
}

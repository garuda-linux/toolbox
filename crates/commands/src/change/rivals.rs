use toolbox_catalog::ToggleCatalog;
use toolbox_core::ChangeSet;
use toolbox_core::features::toggles;
use toolbox_plan::{EntryId, Toggle};
use toolbox_state::Snapshot;

use super::toggle_refused;

/// A note for each switch that conflicts with one of `ids` and stays on.
/// `queued` is the queue before `ids` are added.
pub fn staying(
    catalogs: &[&ToggleCatalog],
    ids: &[EntryId],
    want: Toggle,
    snapshot: &Snapshot,
    queued: &ChangeSet,
) -> Vec<String> {
    let mut changes = queued.clone();
    let mut notes = Vec::new();

    for id in ids {
        let Some(catalog) = catalogs.iter().find(|catalog| catalog.entry(id).is_some()) else {
            continue;
        };

        let Ok(rivals) = toggles::toggle(catalog, id, want, snapshot, &mut changes) else {
            continue;
        };

        notes.extend(rivals.iter().filter_map(|stays| {
            let rival = catalog.entry(&stays.rival)?;
            let why = toggle_refused(&stays.why, || rival.requires().clone());

            Some(format!(
                "`{}` conflicts with `{id}` but stays on: {}",
                stays.rival,
                why.message()
            ))
        }));
    }

    notes
}

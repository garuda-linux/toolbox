//! The queue an edit starts from, as the window would show it.

use toolbox_core::features::Rejected;
use toolbox_core::{ChangeSet, ChangeView, Outcome};
use toolbox_state::Snapshot;

use super::store::Store;
use super::{Failed, restore, show};

pub(super) struct Held {
    pub changes: ChangeSet,
    /// What a page's guard dropped from `changes`, told already.
    pub rejected: Vec<Rejected>,
}

impl Held {
    pub fn left_out(&self) -> Vec<ChangeView> {
        self.rejected
            .iter()
            .map(|gone| ChangeView {
                domain: gone.domain,
                key: gone.key.clone(),
                summary: gone.summary.clone(),
                outcome: Outcome::default(),
            })
            .collect()
    }
}

/// The queue against `snapshot`, held for an edit. Each change a page's
/// guard dropped from it or gave another program goes to `tell`, as the file
/// keeps those.
///
/// # Errors
///
/// [`Failed::Store`] when the queue could not be held or read.
pub(super) fn held(
    store: &dyn Store,
    snapshot: &Snapshot,
    tell: impl FnMut(&str),
) -> Result<Held, Failed> {
    store.hold().map_err(Failed::Store)?;
    let mut changes = restore(&store.saved().map_err(Failed::Store)?, snapshot);
    let rejected = show::rechecked(&mut changes, snapshot, tell);

    Ok(Held { changes, rejected })
}

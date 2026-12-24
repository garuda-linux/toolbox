//! The home folders a queued removal can no longer delete, as its user went
//! before the apply. The change is met then and never reaches the helper,
//! which names the folder otherwise.

#[cfg(test)]
mod tests;

use std::path::Path;

use toolbox_core::ChangeSet;
use toolbox_plan::UserName;
use toolbox_services::queue::{gone_users, home_stays};
use toolbox_state::Snapshot;

/// What stays of each user of `queued` that is gone from `system`, looked
/// for below `root`. `queued` is the queue before the system's state drops
/// what it met.
pub(super) fn left(queued: &ChangeSet, system: &Snapshot, root: &Path) -> Vec<String> {
    gone_users(queued, system)
        .iter()
        .map(|user| words(user, root))
        .collect()
}

/// In the helper's words.
fn words(user: &UserName, root: &Path) -> String {
    if home_stays(user, root) {
        format!(
            "{user} was removed already. Its home folder /home/{user} is still there and was not deleted"
        )
    } else {
        format!(
            "{user} was removed already. There is no /home/{user} to delete, a home folder elsewhere would still be there"
        )
    }
}

//! What leaves the queue in a way its user would not see: the system met
//! the change without all of it, or the change can no longer run, or only with
//! another program.

#[cfg(test)]
mod tests;

use std::path::Path;

use toolbox_core::domains::RemovedUsers;
use toolbox_core::features::Rejected;
use toolbox_core::{ChangeSet, Domain as _, Outcome};
use toolbox_plan::{HomeFolder, UserName};
use toolbox_state::Snapshot;
use toolbox_state::accounts::Accounts;

#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use = "nothing else tells the user of it"]
pub enum Dropped {
    /// The user went before the removal ran, which should have deleted the
    /// home folder too. See [`home_stays`].
    Home(UserName),
    /// A page's rule refuses it by now.
    Rejected(Rejected),
    /// garuda-update, the program of the queued update, is gone. The update
    /// stays, for pacman.
    GarudaUpdate,
}

/// The users of `queued` whose removal deletes the home folder and who are
/// gone from `system`, without those the queue's own run removed.
pub fn gone_users(queued: &ChangeSet, system: &Snapshot) -> Vec<UserName> {
    let Some(accounts) = system.part::<Accounts>() else {
        return Vec::new();
    };

    let views = queued.views();

    // A cut removal may have left the folder, so it is looked for too.
    let succeeded = |outcome: &Outcome| match outcome {
        Outcome::Succeeded => true,
        Outcome::Untried | Outcome::NotRun | Outcome::Started | Outcome::Failed { step: _ } => {
            false
        }
    };

    let removed_here = |user: &UserName| {
        views.iter().any(|view| {
            view.domain == RemovedUsers::ID && succeeded(&view.outcome) && view.key == user.as_str()
        })
    };

    queued
        .queued_iter::<RemovedUsers>()
        .filter(|(user, removal)| {
            removal.home == HomeFolder::Delete
                && accounts.user(user).is_none()
                && !removed_here(user)
        })
        .map(|(user, _)| user.clone())
        .collect()
}

/// Whether a folder of the gone `user` is still in `/home` below `root`.
/// With the account went the entry that names its home, so only the folder
/// useradd would have made can be looked for.
pub fn home_stays(user: &UserName, root: &Path) -> bool {
    std::fs::symlink_metadata(root.join("home").join(user.as_str())).is_ok()
}

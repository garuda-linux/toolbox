//! The guard of a queued system update. It names the program that runs it,
//! which may be gone since.

use toolbox_plan::Upgrader;
use toolbox_state::parts::InstalledPackages;
use toolbox_state::probes::{FailedProbes, Probe, Read};

use super::{Operation, Operations, Task, upgrader_for};
use crate::features::missing::{Wait, ended, part_or_wait};
use crate::features::{Rejected, reject};
use crate::{ChangeSet, Snapshot};

/// The program of the queued system update.
pub fn queued_upgrader(changes: &ChangeSet) -> Option<Upgrader> {
    match changes.wish::<Operations>(&Operation::UpgradeSystem)? {
        Task::UpgradeSystem { upgrader } => Some(*upgrader),
        Task::RefreshKeyring
        | Task::RemoveDatabaseLock
        | Task::RemoveOrphans
        | Task::CleanPackageCache => None,
    }
}

/// Whether the guards gave the update that `before` was to run to pacman. The
/// frontends tell it, as another program asks other questions.
pub fn fell_back_to_pacman(before: Option<Upgrader>, changes: &ChangeSet) -> bool {
    before.is_some_and(|before| before != Upgrader::Pacman)
        && queued_upgrader(changes) == Some(Upgrader::Pacman)
}

/// Lets pacman run a queued system update whose garuda-update is gone. pacman
/// is always there, as the package of this app depends on it.
///
/// Unread packages hold no other operation and no update of pacman.
///
/// # Errors
///
/// [`Wait`] before the first probe and while the packages could not be read.
pub fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Result<Vec<Rejected>, Wait> {
    ended(Read::of(snapshot, snapshot.part::<FailedProbes>(), &[]))?;

    let Some(saved) = queued_upgrader(changes).filter(|saved| *saved != Upgrader::Pacman) else {
        return Ok(Vec::new());
    };

    let operation = Operation::UpgradeSystem;
    let installed = snapshot.part::<InstalledPackages>();
    let upgrader = match part_or_wait(snapshot, installed, Probe::Packages)? {
        Ok(installed) => upgrader_for(installed),
        Err(why) => {
            let task = operation.task(saved);
            return Ok(vec![reject::<Operations>(changes, &operation, &task, why)]);
        }
    };

    changes.replace_wish::<Operations>(&operation, operation.task(upgrader));

    if upgrader == Upgrader::Pacman {
        tracing::warn!("the queued update runs with pacman, as garuda-update is gone");
    }

    Ok(Vec::new())
}

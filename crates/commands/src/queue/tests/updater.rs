//! A queued update whose garuda-update was removed since.

use toolbox_core::ChangeSet;
use toolbox_core::features::maintenance::{Task, queue};
use toolbox_plan::{Toggle, Upgrader};
use toolbox_state::Snapshot;
use toolbox_state::parts::InstalledPackages;
use toolbox_state::probes::FailedProbes;

use super::super::held;
use super::Kept;

/// The queue in its file, saved while garuda-update was installed.
pub(in crate::queue) fn saved_update() -> Kept {
    let kept = Kept::new(&[]);
    let mut changes = ChangeSet::default();
    let task = Task::UpgradeSystem {
        upgrader: Upgrader::GarudaUpdate,
    };

    queue(task, Toggle::On, &mut changes, &Snapshot::default());
    *kept.saved.borrow_mut() = changes.to_saved();
    kept
}

pub(in crate::queue) fn only_pacman() -> Snapshot {
    let mut system = Snapshot::default();
    system.insert(FailedProbes::default());
    system.insert(InstalledPackages(["pacman".parse().unwrap()].into()));
    system
}

#[test]
fn an_edit_says_that_the_update_runs_with_another_program() {
    let mut notes = Vec::new();

    let queue = held(&saved_update(), &only_pacman(), |note| {
        notes.push(note.to_owned());
    })
    .unwrap();

    assert_eq!(
        notes,
        ["The update now runs with pacman, as garuda-update is no longer installed."]
    );
    assert_eq!(queue.changes.len(), 1);
}

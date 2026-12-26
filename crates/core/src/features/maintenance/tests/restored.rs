//! The program of a restored system update, which may be gone by now.

use toolbox_plan::{Toggle, Upgrader};
use toolbox_state::parts::InstalledPackages;
use toolbox_state::probes::{FailedProbes, Probe};

use super::super::{Operation, Operations, Task, queue};
use crate::features::Unchecked;
use crate::test_support::packages;
use crate::{ChangeSet, Snapshot, StepEnd, planned};

fn update(upgrader: Upgrader) -> ChangeSet {
    let mut changes = ChangeSet::default();
    let task = Task::UpgradeSystem { upgrader };

    queue(task, Toggle::On, &mut changes, &Snapshot::default());
    changes
}

fn installed(names: &[&str]) -> Snapshot {
    let mut snapshot = Snapshot::default();

    snapshot.insert(FailedProbes::default());
    snapshot.insert(InstalledPackages(packages(names)));
    snapshot
}

fn upgrader(changes: &ChangeSet) -> Option<Upgrader> {
    let Task::UpgradeSystem { upgrader } = changes.wish::<Operations>(&Operation::UpgradeSystem)?
    else {
        panic!("the update became another task");
    };

    Some(*upgrader)
}

/// The program that updates after a restart of the app on a system with
/// `names`.
fn restored(saved: Upgrader, names: &[&str]) -> Option<Upgrader> {
    let mut changes = update(saved);

    assert_eq!(
        Unchecked::all().recheck(&mut changes, &installed(names)),
        []
    );
    upgrader(&changes)
}

#[test]
fn an_update_whose_program_is_gone_takes_the_one_the_page_would() {
    assert_eq!(
        restored(Upgrader::GarudaUpdate, &["pacman"]),
        Some(Upgrader::Pacman)
    );
}

#[test]
fn an_update_keeps_the_program_that_is_still_there() {
    let both = ["pacman", "garuda-update"];

    for saved in [Upgrader::GarudaUpdate, Upgrader::Pacman] {
        assert_eq!(restored(saved, &both), Some(saved));
    }
}

/// Only the command line's `--yes` skips the questions, and it never waits in
/// the queue.
#[test]
fn a_restored_update_asks_its_questions() {
    assert_eq!(
        restored(
            Upgrader::GarudaUpdateUnattended,
            &["pacman", "garuda-update"]
        ),
        Some(Upgrader::GarudaUpdate)
    );
}

/// A failed update stays marked, whatever program runs it next.
#[test]
fn an_update_keeps_its_outcome_with_another_program() {
    let mut changes = update(Upgrader::GarudaUpdate);
    let (_, owners) = planned(&changes);
    changes.finished(&owners, |_| StepEnd::Badly);

    assert_eq!(
        Unchecked::all().recheck(&mut changes, &installed(&["pacman"])),
        []
    );

    assert_eq!(upgrader(&changes), Some(Upgrader::Pacman));
    assert!(
        changes
            .views()
            .iter()
            .all(|view| view.outcome.is_unfinished())
    );
}

#[test]
fn an_update_waits_while_the_packages_are_unread_and_nothing_else_does() {
    let mut failed = Snapshot::default();
    failed.insert(FailedProbes::new([Probe::Packages]));

    for snapshot in [Snapshot::default(), failed.clone()] {
        let mut changes = update(Upgrader::GarudaUpdate);
        let mut unchecked = Unchecked::all();

        assert_eq!(unchecked.recheck(&mut changes, &snapshot), []);
        assert!(unchecked.ready(&changes).is_err());
        assert_eq!(upgrader(&changes), Some(Upgrader::GarudaUpdate));
    }

    let mut orphans = ChangeSet::default();
    let mut unchecked = Unchecked::all();
    queue(
        Task::RemoveOrphans,
        Toggle::On,
        &mut orphans,
        &Snapshot::default(),
    );

    assert_eq!(unchecked.recheck(&mut orphans, &failed), []);
    assert_eq!(unchecked.ready(&orphans), Ok(()));
}

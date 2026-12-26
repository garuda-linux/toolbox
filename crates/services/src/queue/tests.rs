mod build_order;
mod cut_run;
mod mid_run;
mod revision;
mod two_writers;
mod unread_accounts;

use core::sync::atomic::{AtomicBool, Ordering};
use core::time::Duration;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use tempfile::TempDir;
use toolbox_core::domains::{AurPackages, AurWish, DkmsBuilds, Packages};
use toolbox_core::features::packages::aur::AurNames;
use toolbox_core::features::services::Answer;
use toolbox_core::features::{Guard, Refusal};
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, Domain as _, Queued, RestoreError, StepEnd};
use toolbox_plan::protocol::Mode;
use toolbox_plan::{
    DkmsBuild, DkmsModuleName, DkmsVersion, KernelRelease, PackageName, Plan, Toggle,
};
use toolbox_state::Snapshot;
use toolbox_state::kernels::LinuxPackages;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::{NotKeptError, Queue, Restored, read};
use crate::testing::{PATIENCE, until};
use crate::waking::Wake;

/// The plan of a queue that has nothing to ask.
pub(super) fn sendable(queue: &Queue) -> Plan {
    queue.plan().unwrap().agreed(Answer::Missing).unwrap()
}

fn package(name: &str) -> PackageName {
    name.parse().unwrap()
}

fn two_packages() -> ChangeSet {
    let mut changes = ChangeSet::default();
    let snapshot = Snapshot::default();
    changes.want::<Packages>(package("firefox"), Toggle::On, &snapshot);
    changes.want::<Packages>(package("vlc"), Toggle::On, &snapshot);
    changes
}

fn build() -> DkmsBuild {
    DkmsBuild {
        module: DkmsModuleName::new("zfs").unwrap(),
        version: DkmsVersion::new("2.3.1").unwrap(),
        kernel: KernelRelease::new("6.14.0-arch1-1").unwrap(),
    }
}

fn keys(queue: &Queue) -> Vec<String> {
    queue.views().into_iter().map(|view| view.key).collect()
}

/// Waits for the writer task, which runs on its own schedule.
fn wait_for(path: &Path, done: impl Fn(&Path) -> bool) {
    until("the queue file did not settle", || done(path));
}

#[test]
fn a_missing_file_is_an_empty_queue() {
    let folder = TempDir::new().unwrap();

    let (changes, problems) = read(&folder.path().join("changes.json"), &Snapshot::default());

    assert!(changes.is_empty());
    assert!(problems.is_empty(), "a first start lost nothing");
}

#[test]
fn an_unreadable_file_is_an_empty_queue() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    fs::write(&path, "not json").unwrap();

    let (changes, problems) = read(&path, &Snapshot::default());

    assert!(changes.is_empty());
    assert!(matches!(problems[..], [RestoreError::Unreadable(_)]));
}

#[test]
fn views_list_every_queued_change() {
    let queue = Queue::in_memory(two_packages());

    assert_eq!(keys(&queue), ["firefox", "vlc"]);
}

fn remove(queue: &mut Queue, domain: &str, key: &str) {
    let mut changes = queue.changes().clone();
    changes.remove_key(domain, key);
    queue.take_click(changes);
}

#[test]
fn clearing_empties_the_queue() {
    let mut queue = Queue::in_memory(two_packages());

    queue.clear();

    assert!(queue.changes().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn every_change_is_written_and_read_back() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    fs::write(&path, "").unwrap();

    let mut queue = Queue::with_file(
        two_packages(),
        path.clone(),
        &tokio::runtime::Handle::current(),
        Wake::none(),
        Restored::Whole,
    );

    remove(&mut queue, "packages", "vlc");

    let written = path.clone();
    tokio::task::spawn_blocking(move || {
        wait_for(&written, |file| {
            read(file, &Snapshot::default()).0.len() == 1
        });
    })
    .await
    .unwrap();

    let (restored, _) = read(&path, &Snapshot::default());
    assert_eq!(restored.views()[0].key, "firefox");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_queue_removes_its_file() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    fs::write(&path, "").unwrap();

    let mut queue = Queue::with_file(
        two_packages(),
        path.clone(),
        &tokio::runtime::Handle::current(),
        Wake::none(),
        Restored::Whole,
    );

    queue.clear();

    tokio::task::spawn_blocking(move || wait_for(&path, |file| !file.exists()))
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queue_that_cannot_be_written_tells_the_window() {
    let folder = TempDir::new().unwrap();
    let blocker = folder.path().join("not-a-folder");
    fs::write(&blocker, "").unwrap();
    let woken = Arc::new(AtomicBool::new(false));
    let told = Arc::clone(&woken);

    let mut queue = Queue::with_file(
        ChangeSet::default(),
        blocker.join("changes.json"),
        &tokio::runtime::Handle::current(),
        Wake::new(move || told.store(true, Ordering::SeqCst)),
        Restored::Whole,
    );

    assert!(queue.not_kept().is_none());

    queue.edit(&Snapshot::default(), |changes, snapshot| {
        changes.want::<Packages>(package("firefox"), Toggle::On, snapshot);
    });

    let until = Instant::now() + PATIENCE;
    let failure: NotKeptError = loop {
        if let Some(failure) = queue.not_kept() {
            break failure;
        }

        assert!(Instant::now() < until, "no failed write was told");
        tokio::time::sleep(Duration::from_millis(20)).await;
    };

    assert!(woken.load(Ordering::SeqCst));
    assert!(failure.to_string().contains("not-a-folder"), "{failure}");
    assert!(
        core::error::Error::source(&failure).is_none(),
        "the cause is in the text already"
    );
    assert!(queue.not_kept().is_none(), "a failure is told once");
}

/// What the guards of the packages domain check against, so a restored
/// queue of packages meets them.
fn package_parts() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(LinuxPackages::default());
    snapshot.insert(SyncPackages::default());
    snapshot.insert(InstalledPackages::default());
    snapshot
}

fn checked(changes: ChangeSet) -> Queue {
    let mut queue = Queue::in_memory(changes);
    queue.meet(&package_parts());
    queue
}

#[test]
fn the_plan_holds_one_step_per_queued_package() {
    let queue = checked(two_packages());

    assert_eq!(sendable(&queue).steps().len(), 1);
    assert!(sendable(&Queue::in_memory(ChangeSet::default())).is_empty());
}

/// Fails closed: a restored queue the guards have not checked is no plan.
#[test]
fn a_restored_queue_is_no_plan_before_its_guards_ran() {
    let queue = Queue::restored_in_memory(two_packages());

    assert!(matches!(
        queue.plan(),
        Err(Refusal::GuardsWaiting {
            guard: Guard::Kernels
        })
    ));
}

#[test]
fn one_offs_are_dropped_and_desired_state_stays() {
    let mut changes = two_packages();
    changes.want::<DkmsBuilds>(build(), Queued, &Snapshot::default());
    let mut queue = checked(changes);

    drop(queue.sent(&sendable(&queue), Mode::Run));
    queue.plan_started();
    queue.plan_finished(Some(&|_| StepEnd::Well));

    let domains: Vec<&str> = queue.views().into_iter().map(|view| view.domain).collect();
    assert_eq!(domains, [Packages::ID, Packages::ID]);
}

/// A ping or a log read from a page ends too, and leaves the queued work.
#[test]
fn the_end_of_another_plan_keeps_the_one_offs() {
    let mut changes = ChangeSet::default();
    changes.want::<DkmsBuilds>(build(), Queued, &Snapshot::default());
    let mut queue = Queue::in_memory(changes);

    queue.plan_started();
    queue.plan_finished(Some(&|_| StepEnd::Well));

    assert_eq!(queue.views().len(), 1);
}

fn installed(names: &[&str]) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(
        names.iter().map(|name| package(name)).collect(),
    ));
    snapshot
}

#[test]
fn a_snapshot_drops_what_the_system_already_fulfils() {
    let mut changes = ChangeSet::default();
    let unknown = Snapshot::default();
    changes.want::<Packages>(package("firefox"), Toggle::On, &unknown);
    changes.want::<Packages>(package("steam"), Toggle::Off, &unknown);
    changes.want::<Packages>(package("vlc"), Toggle::On, &unknown);
    let mut queue = Queue::in_memory(changes);

    queue.meet(&installed(&["firefox"]));

    assert_eq!(keys(&queue), vec!["vlc".to_owned()]);
}

#[test]
fn a_snapshot_without_the_part_keeps_the_queue() {
    let mut queue = Queue::in_memory(two_packages());

    queue.meet(&Snapshot::default());

    assert_eq!(queue.changes().len(), 2);
}

#[test]
fn an_edit_sees_the_snapshot_and_changes_the_queue() {
    let mut queue = Queue::in_memory(ChangeSet::default());
    let snapshot = installed(&["firefox"]);

    let queued = queue.edit(&snapshot, |changes, snapshot| {
        changes.want::<Packages>(package("firefox"), Toggle::Off, snapshot);
        changes.want::<Packages>(package("firefox-esr"), Toggle::On, snapshot);
        changes.len()
    });

    assert_eq!(queued, 2);
    assert_eq!(queue.changes().len(), 2);
}

#[test]
fn the_revision_moves_with_each_change_and_only_then() {
    let mut queue = Queue::in_memory(two_packages());
    let start = queue.revision();

    remove(&mut queue, "packages", "nothing-queued");
    assert_eq!(queue.revision(), start);

    remove(&mut queue, "packages", "firefox");
    let removed = queue.revision();
    assert_ne!(removed, start);

    queue.edit(&Snapshot::default(), |changes, snapshot| {
        changes.want::<Packages>(package("gimp"), Toggle::On, snapshot);
    });
    assert_ne!(queue.revision(), removed);
}

#[test]
fn an_edit_from_a_command_joins_the_queue_and_the_next_snapshot_settles_it() {
    let mut queue = Queue::in_memory(two_packages());
    let mut wanted = two_packages();
    wanted.remove::<Packages>(&package("vlc"));
    wanted.want::<Packages>(package("gimp"), Toggle::On, &Snapshot::default());
    wanted.want::<Packages>(package("steam"), Toggle::On, &Snapshot::default());
    let edit = super::edit::QueueEdit::between(&two_packages(), &wanted);
    let start = queue.revision();

    queue.take(&edit, &toolbox_core::domains::all());
    assert_eq!(keys(&queue), ["firefox", "gimp", "steam"]);

    queue.meet(&installed(&["steam"]));
    assert_eq!(keys(&queue), ["firefox", "gimp"]);
    assert_ne!(queue.revision(), start);
}

#[test]
fn a_queue_written_by_a_command_reads_back() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");

    super::store(&path, &two_packages().to_saved()).unwrap();
    assert_eq!(read(&path, &Snapshot::default()).0.len(), 2);

    super::store(&path, &ChangeSet::default().to_saved()).unwrap();
    assert!(!path.exists());
}

/// The install failed, yet another program put firefox in place, so only
/// vlc waits for the next apply.
#[test]
fn a_failed_install_leaves_the_queue_when_the_system_shows_the_package() {
    let mut queue = Queue::in_memory(two_packages());

    drop(queue.sent(&sendable(&queue), Mode::Run));
    queue.plan_started();
    queue.plan_finished(Some(&|_| StepEnd::Badly));
    queue.meet(&installed(&["firefox"]));

    let failed: Vec<bool> = queue
        .views()
        .iter()
        .map(|change| change.outcome.is_unfinished())
        .collect();

    assert_eq!(keys(&queue), ["vlc"]);
    assert_eq!(failed, [true]);
}

/// A dry run skips every step, so it tells no change that it failed.
#[test]
fn a_dry_run_marks_no_change() {
    let mut queue = Queue::in_memory(two_packages());

    drop(queue.sent(&sendable(&queue), Mode::DryRun));
    queue.plan_started();
    queue.plan_finished(None);
    queue.meet(&installed(&["firefox", "vlc"]));

    assert_eq!(queue.views(), []);
}

use core::time::Duration;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use parking_lot::Mutex;
use tempfile::TempDir;
use toolbox_core::domains::Packages;
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, RestoreError, SAVED_VERSION};
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;

use super::disk::Disk;
use super::{
    Locked, Restored, applied_elsewhere, keep_after_others, keep_aside, lock, read, store,
};
use crate::queue::{Flushed, Looked, Queue};
use crate::testing::until;
use crate::waking::Wake;

fn firefox() -> ChangeSet {
    let mut changes = ChangeSet::default();
    let package = PackageName::new("firefox").unwrap();
    changes.want::<Packages>(package, Toggle::On, &Snapshot::default());
    changes
}

fn backup(path: &Path) -> PathBuf {
    path.with_file_name("changes.json.bak")
}

/// A shape change fails the typed parse, the version still names why.
#[test]
fn a_file_of_another_version_is_dropped_for_its_version() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let text = format!("{{\"version\":{},\"queue\":[]}}", SAVED_VERSION + 1);
    fs::write(&path, text).unwrap();

    let (changes, problems) = read(&path, &Snapshot::default());

    assert!(changes.is_empty());
    assert!(
        matches!(problems[..], [RestoreError::Version(version)] if version == SAVED_VERSION + 1),
        "{problems:?}"
    );
}

#[test]
fn a_file_kept_aside_replaces_the_older_backup() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    fs::write(backup(&path), "older").unwrap();
    fs::write(&path, "newer").unwrap();

    keep_aside(&path).unwrap();

    assert!(!path.exists());
    assert_eq!(fs::read_to_string(backup(&path)).unwrap(), "newer");
}

/// `queue apply` of another session holds the lock for minutes, and a run
/// waits for the write that marks its changes.
#[test]
fn a_write_passes_a_lock_that_stays_held() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let _command = lock(&path).unwrap();
    let disk = Mutex::new(Disk::new(&path, ChangeSet::default(), Restored::Whole));
    let waits = Duration::from_millis(50);
    let started = Instant::now();

    keep_after_others(&disk, &path, (1, firefox()), waits);

    assert!(started.elapsed() >= waits);
    assert_eq!(read(&path, &Snapshot::default()).0.len(), 1);
}

#[test]
fn nothing_to_keep_aside_is_no_failure() {
    let folder = TempDir::new().unwrap();

    keep_aside(&folder.path().join("changes.json")).unwrap();
}

/// The first write after a lossy restore keeps what was dropped findable.
#[tokio::test(flavor = "multi_thread")]
async fn a_lossy_restore_keeps_the_old_file_before_the_first_write() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    fs::write(&path, "not json").unwrap();

    let mut queue = Queue::with_file(
        ChangeSet::default(),
        path.clone(),
        &tokio::runtime::Handle::current(),
        Wake::none(),
        Restored::Lossy,
    );

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "not json",
        "no write yet"
    );
    queue.edit(&Snapshot::default(), |changes, _| *changes = firefox());

    let written = path.clone();
    tokio::task::spawn_blocking(move || {
        until("the queue file did not settle", || {
            read(&written, &Snapshot::default()).0.len() == 1
        });
    })
    .await
    .unwrap();

    assert_eq!(fs::read_to_string(backup(&path)).unwrap(), "not json");
}

#[test]
fn a_flush_writes_the_queue_at_once() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();

    // The runtime never runs, so its task writes nothing.
    let queue = Queue::with_file(
        firefox(),
        path.clone(),
        runtime.handle(),
        Wake::none(),
        Restored::Whole,
    );

    assert_eq!(queue.flush().unwrap(), Flushed::Kept);

    assert_eq!(read(&path, &Snapshot::default()).0.len(), 1);
}

/// Started once more after a stop, then told: a writer that keeps
/// stopping would never keep the queue.
#[test]
fn a_writer_that_stops_twice_is_told_once() {
    let folder = TempDir::new().unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();

    let handle = runtime.handle().clone();
    let mut queue = Queue::with_file(
        firefox(),
        folder.path().join("changes.json"),
        &handle,
        Wake::none(),
        Restored::Whole,
    );

    // Its tasks go with the runtime, and a task started later is dropped.
    drop(runtime);

    assert!(queue.not_kept().is_none(), "started once more");
    let told = queue.not_kept().expect("the second stop is told");
    assert!(told.to_string().contains("stopped"), "{told}");
    assert!(queue.not_kept().is_none(), "told once");
}

#[test]
fn a_held_lock_means_the_queue_is_applied_elsewhere() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();

    let mut queue = Queue::with_file(
        firefox(),
        path.clone(),
        runtime.handle(),
        Wake::none(),
        Restored::Whole,
    );

    assert!(!applied_elsewhere(&path), "no lock file yet");

    let held = lock(&path).unwrap();
    assert!(applied_elsewhere(&path));
    assert_eq!(queue.look_now(), Looked::Applied);

    drop(held);
    assert!(!applied_elsewhere(&path));
    assert_ne!(queue.look_now(), Looked::Applied);
    let mut unwritten = Queue::in_memory(firefox());
    assert_eq!(unwritten.look_now(), Looked::Same);
}

#[test]
fn an_older_snapshot_never_lands_after_a_newer_one() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let mut disk = Disk::new(&path, ChangeSet::default(), Restored::Whole);

    disk.keep(&path, 2, &firefox(), Locked::Yield).unwrap();
    disk.keep(&path, 1, &ChangeSet::default(), Locked::Yield)
        .unwrap();

    assert_eq!(read(&path, &Snapshot::default()).0.len(), 1);
}

#[test]
fn a_snapshot_that_failed_to_land_is_written_again() {
    let folder = TempDir::new().unwrap();
    let blocker = folder.path().join("state");
    let path = blocker.join("changes.json");
    fs::write(&blocker, "").unwrap();
    let mut disk = Disk::new(&path, ChangeSet::default(), Restored::Whole);

    disk.keep(&path, 1, &firefox(), Locked::Yield).unwrap_err();
    fs::remove_file(&blocker).unwrap();
    disk.keep(&path, 1, &firefox(), Locked::Yield).unwrap();

    assert_eq!(read(&path, &Snapshot::default()).0.len(), 1);
}

/// The moved file is no queue another writer cleared.
#[test]
fn a_file_kept_aside_takes_nothing_back() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    store(&path, &firefox().to_saved()).unwrap();
    let mut disk = Disk::new(&path, firefox(), Restored::Lossy);

    // The old file cannot take the place of a folder.
    fs::create_dir_all(backup(&path)).unwrap();
    disk.keep(&path, 1, &firefox(), Locked::Yield).unwrap_err();
    fs::remove_dir(backup(&path)).unwrap();

    disk.keep(&path, 1, &firefox(), Locked::Yield).unwrap();
    disk.look(&path);

    assert!(!disk.has_found());
    assert!(backup(&path).exists());
}

/// The old file moved, and the disk was full for the new one. No file
/// permission allows the one and refuses the other, so the test stops
/// where the failed write does.
#[test]
fn a_write_that_fails_after_the_move_takes_nothing_back() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    store(&path, &firefox().to_saved()).unwrap();
    let mut disk = Disk::new(&path, firefox(), Restored::Lossy);

    disk.move_aside(&path).unwrap();
    disk.look(&path);
    assert!(!disk.has_found());

    disk.keep(&path, 1, &firefox(), Locked::Yield).unwrap();
    assert!(!disk.has_found());
    assert_eq!(read(&path, &Snapshot::default()).0.len(), 1);
    assert_eq!(read(&backup(&path), &Snapshot::default()).0.len(), 1);
}

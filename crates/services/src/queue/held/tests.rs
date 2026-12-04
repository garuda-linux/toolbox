use std::fs;
use std::path::Path;

use tempfile::TempDir;
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_core::domains::Packages;
use toolbox_core::testing::Queue as _;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;

use crate::queue::{Queue, lock, read, store};
use crate::testing::until;
use crate::waking::Wake;

fn package(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

fn installing(names: &[&str]) -> ChangeSet {
    let mut changes = ChangeSet::default();
    for name in names {
        changes.want::<Packages>(package(name), Toggle::On, &Snapshot::default());
    }

    changes
}

fn queued(path: &Path) -> Vec<String> {
    let (changes, _problems) = read(path, &Snapshot::default());
    changes
        .queued::<Packages>()
        .into_iter()
        .map(|(name, _wish)| name.as_str().to_owned())
        .collect()
}

/// `queue apply` ended: the window takes the file back, keeps what it
/// queued meanwhile and writes the queue from then on.
#[test]
fn a_held_queue_comes_back_once_the_lock_is_free() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    store(&path, &installing(&["firefox"]).to_saved()).unwrap();
    let runtime = Runtime::new().unwrap();
    let held = lock(&path).unwrap();

    let mut queue = Queue::held(path.clone(), runtime.handle(), Wake::none());
    queue.edit(&Snapshot::default(), |changes, snapshot| {
        changes.want::<Packages>(package("vim"), Toggle::On, snapshot);
    });

    assert!(queue.applied_elsewhere());
    assert!(queue.freed().is_none());
    assert_eq!(queued(&path), ["firefox"], "the held file is the run's");

    drop(held);
    let mut problems = None;
    until("the queue never came back", || {
        problems = queue.freed();
        problems.is_some()
    });

    assert_eq!(problems, Some(Vec::new()));
    assert!(!queue.applied_elsewhere());
    assert_eq!(queue.changes().len(), 2);
    until("the queue was never written", || {
        queued(&path) == ["firefox", "vim"]
    });
    assert!(queue.freed().is_none(), "the queue comes back once");
}

/// A file the run left broken is a lost queue, as at start.
#[test]
fn a_broken_file_after_the_run_is_told_as_lost() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let runtime = Runtime::new().unwrap();
    let held = lock(&path).unwrap();
    fs::write(&path, "not a queue").unwrap();

    let mut queue = Queue::held(path, runtime.handle(), Wake::none());
    drop(held);

    let mut problems = None;
    until("the queue never came back", || {
        problems = queue.freed();
        problems.is_some()
    });

    assert_eq!(problems.map(|problems| problems.len()), Some(1));
    assert!(queue.changes().is_empty());
}

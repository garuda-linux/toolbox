use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use tempfile::TempDir;
use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::confirm::Signal;
use toolbox_core::domains::Packages;
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, RestoreError};
use toolbox_plan::Toggle;
use toolbox_services::queue::applied_elsewhere;
use toolbox_services::queue::edit::QueueEdit;
use toolbox_state::Snapshot;

use super::{File, Store as _, StoreError};
use crate::interrupt::{Presses, Stopper};
use crate::out::OutputSettings;
use crate::queue::Failed;

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().unwrap());

fn firefox() -> ChangeSet {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>("firefox".parse().unwrap(), Toggle::On, &Snapshot::default());
    changes
}

fn file(path: PathBuf) -> File {
    File::new(path, RUNTIME.handle().clone(), OutputSettings::default())
}

#[test]
fn without_a_file_the_queue_is_empty() {
    let folder = TempDir::new().unwrap();
    let file = file(folder.path().join("changes.json"));

    assert_eq!(file.saved().unwrap().changes, []);
    assert!(!file.in_window());
}

/// A FIFO would block the read until a writer came.
#[test]
fn a_queue_that_is_no_regular_file_is_refused_and_stays() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &path,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::RUSR,
        0,
    )
    .unwrap();

    let file = file(path.clone());
    let edit = QueueEdit::between(&ChangeSet::default(), &firefox());

    for refused in [file.saved().map(drop), file.edit(&edit)] {
        assert_eq!(
            refused.unwrap_err().to_string(),
            format!(
                "the queue cannot be read: {}: it is no regular file",
                path.display()
            )
        );
    }

    assert!(path.exists());
}

#[test]
fn an_edit_lands_in_the_file_and_its_folder_is_made() {
    let folder = TempDir::new().unwrap();
    let file = file(folder.path().join("state").join("changes.json"));

    file.edit(&QueueEdit::between(&ChangeSet::default(), &firefox()))
        .unwrap();

    assert_eq!(file.saved().unwrap(), firefox().to_saved());

    file.edit(&QueueEdit::between(&firefox(), &ChangeSet::default()))
        .unwrap();
    assert!(!file.path.exists());
}

/// Two commands at once each read, change and write the file. The lock
/// makes the second wait, so neither change is lost.
#[test]
fn an_edit_waits_for_the_lock_of_another_command() {
    use rustix::fs::{FlockOperation, flock};

    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let held = std::fs::File::create(folder.path().join("changes.json.lock")).unwrap();

    flock(&held, FlockOperation::LockExclusive).unwrap();

    let (editing, started) = crossbeam_channel::bounded(1);
    let waiting = std::thread::Builder::new()
        .name("second command".to_owned())
        .spawn({
            let path = path.clone();

            move || {
                editing.send(()).unwrap();
                file(path)
                    .edit(&QueueEdit::between(&ChangeSet::default(), &firefox()))
                    .unwrap();
            }
        })
        .unwrap();

    started.recv().unwrap();
    assert!(!path.exists(), "the edit did not wait for the lock");

    drop(held);
    waiting.join().unwrap();

    assert_eq!(file(path).saved().unwrap(), firefox().to_saved());
}

/// `queue apply` holds the queue for its whole run. Its own settling edit
/// goes on under the held lock, a window sees the queue as taken until the
/// run ends.
#[test]
fn a_held_queue_takes_its_own_edits_and_shuts_out_the_window() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let held = file(path.clone());

    held.hold().unwrap();
    held.hold().unwrap();
    assert!(applied_elsewhere(&path));

    held.edit(&QueueEdit::between(&ChangeSet::default(), &firefox()))
        .unwrap();
    assert_eq!(held.saved().unwrap(), firefox().to_saved());

    drop(held);
    assert!(!applied_elsewhere(&path));
}

#[test]
fn a_folder_that_is_a_file_fails_the_edit_with_its_error() {
    let folder = TempDir::new().unwrap();
    std::fs::write(folder.path().join("state"), "").unwrap();
    let file = file(folder.path().join("state").join("changes.json"));

    let problem = file
        .edit(&QueueEdit::between(&ChangeSet::default(), &firefox()))
        .unwrap_err();

    assert!(
        matches!(&problem, StoreError::File { path, error: _ } if *path == folder.path().join("state/changes.json.lock")),
        "{problem:?}"
    );
}

/// `queue apply` behind another command's lock says why it waits, as an
/// edit does, instead of looking hung.
#[test]
fn a_hold_behind_another_lock_says_it_waits() {
    use rustix::fs::{FlockOperation, flock};

    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let held = std::fs::File::create(folder.path().join("changes.json.lock")).unwrap();
    flock(&held, FlockOperation::LockExclusive).unwrap();

    let (noted, note) = crossbeam_channel::bounded(1);
    let waiting = std::thread::Builder::new()
        .name("queue apply".to_owned())
        .spawn(move || {
            let quiet = || Stopper::new(Arc::new(Presses::default()));
            file(path)
                .lock_noting(quiet, || noted.send(()).unwrap())
                .map(drop)
        })
        .unwrap();

    note.recv().unwrap();
    assert!(!waiting.is_finished(), "the hold did not wait for the lock");

    drop(held);
    waiting.join().unwrap().unwrap();
}

#[test]
fn a_signal_ends_the_wait_for_the_queue_with_its_own_exit() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let applying = file(path.clone());
    applying.hold().unwrap();

    let presses = Arc::new(Presses::default());
    let stopper = || Stopper::new(Arc::clone(&presses));

    let problem = file(path)
        .lock_noting(stopper, || presses.signal(Signal::Quit))
        .unwrap_err();

    assert!(
        matches!(problem, StoreError::Stopped(Exit::Quit)),
        "{problem:?}"
    );
    assert_eq!(Failed::Store(problem).exit(), Exit::Quit);
}

/// `queue add` reads the queue and then edits it, the warning comes once.
#[test]
fn a_queue_that_cannot_be_restored_is_warned_about_once() {
    let file = file(PathBuf::from("/nonexistent/changes.json"));
    let problems = [RestoreError::Version(6)];

    assert!(file.first_warning(&problems).is_some());
    assert_eq!(file.first_warning(&problems), None);
}

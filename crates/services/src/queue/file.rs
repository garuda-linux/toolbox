//! The queue's file: read once at start, then written by one task after
//! every change. A restore that lost changes keeps the old file aside
//! before the first write replaces it.

mod disk;
mod lock;
mod task;
#[cfg(test)]
mod tests;

use core::time::Duration;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use crossbeam_channel::Receiver;
use parking_lot::Mutex;
use tokio::runtime::Handle;
use tokio::sync::{oneshot, watch};
use tokio::task::JoinHandle;
use toolbox_config::write_private;
use toolbox_core::{ChangeSet, RestoreError, SavedChanges, domains};
use toolbox_fs::absent_as_none;
use toolbox_state::Snapshot;

use self::disk::Disk;
#[cfg(any(test, feature = "testing"))]
pub use self::disk::Writing;
#[cfg(any(test, feature = "testing", feature = "selftest"))]
pub use self::lock::lock;
pub use self::lock::{applied_elsewhere, lock_path};
use self::task::{start, stopped};
use super::edit::QueueEdit;
use super::{Looked, NotKeptError};
use crate::waking::Wake;

/// How long the task waits before it tries a write again that a command
/// held up.
const TRY_EVERY: Duration = Duration::from_secs(1);

/// How long a run waits for another writer of the file, short enough for a run
/// nobody else ends. A `queue add` mostly holds it for less, but far longer
/// while it downloads the AUR's index or asks for a password.
const RUN_WAITS: Duration = Duration::from_secs(3);
const RUN_TRIES_EVERY: Duration = Duration::from_millis(20);

/// How the file came back at start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    Whole,
    /// Changes were dropped. The old file goes to `changes.json.bak`
    /// before the first write, so what was dropped can still be found.
    Lossy,
}

impl Restored {
    pub const fn of(problems: &[RestoreError]) -> Self {
        if problems.is_empty() {
            Self::Whole
        } else {
            Self::Lossy
        }
    }
}

/// A snapshot of the queue and its place in the order of snapshots.
type Numbered = (u64, ChangeSet);

/// Whether a write waits for the lock another writer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Locked {
    /// The task leaves the file alone and tries again later.
    Yield,
    /// For a write that cannot wait for a run of minutes. Every command
    /// reads the file again right before it writes, so only a write in that
    /// moment gets lost. A run's own write tries [`Self::Yield`] first.
    Pass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kept {
    Done,
    /// Another writer holds the lock.
    Waits,
}

/// The task that writes the file, and what it needs to start once more.
#[derive(Debug)]
pub(super) struct Writer {
    path: PathBuf,
    runtime: Handle,
    wake: Wake,
    newest: watch::Sender<Numbered>,
    failed: Receiver<NotKeptError>,
    /// What the task, the window and its close share.
    disk: Arc<Mutex<Disk>>,
    life: Life,
    /// When a look last found that another program applies the queue.
    applied_at: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Life {
    First,
    Restarted,
    /// The second stop was told. A writer that keeps stopping is not
    /// started again, and the toast shows once.
    Gone,
}

impl Writer {
    pub(super) fn spawn(
        changes: ChangeSet,
        path: PathBuf,
        runtime: &Handle,
        wake: Wake,
        restored: Restored,
    ) -> Self {
        let disk = Arc::new(Mutex::new(Disk::new(&path, changes.clone(), restored)));
        let (newest, failed) = start((0, changes), &path, runtime, wake.clone(), &disk);

        Self {
            path,
            runtime: runtime.clone(),
            wake,
            newest,
            failed,
            disk,
            life: Life::First,
            applied_at: None,
        }
    }

    /// The newest failed write since the last call. A writer that stopped
    /// starts once more and writes what it may have missed. A second stop
    /// is told, once.
    pub(super) fn failure(&mut self) -> Option<NotKeptError> {
        let failed = self.failed.try_iter().last();
        if self.life == Life::Gone || !self.newest.is_closed() {
            return failed;
        }

        if self.life == Life::Restarted {
            self.life = Life::Gone;
            return Some(failed.unwrap_or_else(|| stopped(&self.path)));
        }

        tracing::warn!("the queue writer stopped, starting it once more");
        self.life = Life::Restarted;
        let newest = self.newest.borrow().clone();
        let (newest, told) = start(
            newest,
            &self.path,
            &self.runtime,
            self.wake.clone(),
            &self.disk,
        );

        newest.send_modify(|_| {});
        self.newest = newest;
        self.failed = told;
        None
    }

    /// Writes `changes` on the calling thread, for the window's close: the
    /// task may not reach the last change before the runtime stops.
    pub(super) fn flush(&self, changes: &ChangeSet) -> Result<(), NotKeptError> {
        let number = self.send(changes.clone());
        self.disk
            .lock()
            .keep(&self.path, number, changes, Locked::Pass)
            .map(|_| ())
    }

    /// [`Self::flush`] off the frame, after other writers of the file.
    /// `unsettled` goes once the file holds `changes` or could not take them.
    pub(super) fn flush_soon(
        &self,
        changes: ChangeSet,
        unsettled: Option<oneshot::Sender<()>>,
    ) -> JoinHandle<()> {
        let number = self.send(changes.clone());
        let disk = Arc::clone(&self.disk);
        let path = self.path.clone();

        self.runtime.spawn_blocking(move || {
            keep_after_others(&disk, &path, (number, changes), RUN_WAITS);
            drop(unsettled);
        })
    }

    /// Hands `changes` to the task under the next number, and returns it.
    pub(super) fn send(&self, changes: ChangeSet) -> u64 {
        let mut number = 0;
        self.newest.send_modify(|(newest, kept)| {
            *newest += 1;
            number = *newest;
            *kept = changes;
        });
        number
    }

    /// Lets the task see whether another writer changed the file.
    pub(super) fn look(&self) {
        self.newest.send_modify(|_| {});
    }

    /// [`Self::look`] on the calling thread, before a plan is made of the
    /// queue, with what other writers did since the last call. The task
    /// holds the queue's lock too while it writes, which is no run.
    pub(super) fn look_now(&self) -> (Looked, Vec<QueueEdit>) {
        let Some(mut disk) = self.disk.try_lock() else {
            return (Looked::Busy, Vec::new());
        };

        if applied_elsewhere(&self.path) {
            return (Looked::Applied, Vec::new());
        }

        disk.look(&self.path);
        let found = disk.take_found();
        if found.is_empty() {
            (Looked::Same, found)
        } else {
            (Looked::Changed, found)
        }
    }

    /// What other writers did to the file since the last call. While one of
    /// them applies the queue, its changes are neither done nor cut off, so
    /// they wait for its end, looked for once in [`TRY_EVERY`].
    pub(super) fn found(&mut self) -> Vec<QueueEdit> {
        if self.applied_at.is_some_and(|at| at.elapsed() < TRY_EVERY) {
            return Vec::new();
        }

        let Some(mut disk) = self.disk.try_lock().filter(|disk| disk.has_found()) else {
            return Vec::new();
        };

        if !applied_elsewhere(&self.path) {
            return disk.take_found();
        }

        self.applied_at = Some(Instant::now());
        let wake = self.wake.clone();
        drop(self.runtime.spawn(async move {
            tokio::time::sleep(TRY_EVERY).await;
            wake.wake();
        }));

        Vec::new()
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn writing(&self) -> Writing {
        Writing::of(&self.disk)
    }
}

/// Writes `changes` once no other writer holds the file, and after `waits`
/// all the same. A failed write is only logged, as the task tries it once
/// more and tells of it.
fn keep_after_others(
    disk: &Mutex<Disk>,
    path: &Path,
    (number, changes): Numbered,
    waits: Duration,
) {
    let started = Instant::now();
    loop {
        let locked = if started.elapsed() < waits {
            Locked::Yield
        } else {
            Locked::Pass
        };

        let kept = disk.lock().keep(path, number, &changes, locked);
        match kept {
            Ok(Kept::Waits) => std::thread::sleep(RUN_TRIES_EVERY),
            Ok(Kept::Done) => return,
            Err(failure) => {
                tracing::warn!("{failure}");
                return;
            }
        }
    }
}

/// [`Writer::flush`] for changes queued while a command holds the file at
/// `path`. They join what is in it and win over its wish for the same thing.
pub(super) fn join(path: &Path, own: &ChangeSet) -> Result<(), NotKeptError> {
    let (mut changes, problems) = read(path, &Snapshot::default());
    let mut disk = Disk::new(path, changes.clone(), Restored::of(&problems));

    let edit = QueueEdit::between(&ChangeSet::default(), own);
    for problem in edit.apply(&mut changes, &domains::all(), &Snapshot::default()) {
        tracing::warn!("dropped a change queued beside a run: {problem}");
    }

    disk.keep(path, 1, &changes, Locked::Pass).map(|_| ())
}

/// The queue saved at `path`, compared with `snapshot`, and what could not
/// be restored.
///
/// Each problem gets a line in the log. A missing file is an empty queue
/// without a problem. A broken one is an empty queue too.
pub fn read(path: &Path, snapshot: &Snapshot) -> (ChangeSet, Vec<RestoreError>) {
    match text(path) {
        Ok(None) => (ChangeSet::default(), Vec::new()),
        Ok(Some(text)) => restore(path, SavedChanges::parse(&text), snapshot),
        Err(error) => restore(path, Err(RestoreError::NotRead(Arc::new(error))), snapshot),
    }
}

/// `None` for a missing file.
fn text(path: &Path) -> std::io::Result<Option<String>> {
    absent_as_none(toolbox_fs::read_regular(path))
}

fn restore(
    path: &Path,
    saved: Result<SavedChanges, RestoreError>,
    snapshot: &Snapshot,
) -> (ChangeSet, Vec<RestoreError>) {
    let mut changes = ChangeSet::default();
    let problems = match saved {
        Ok(saved) => domains::all().restore(&mut changes, &saved, snapshot),
        Err(problem) => vec![problem],
    };

    for problem in &problems {
        tracing::warn!("dropped from {}: {problem}", path.display());
    }

    (changes, problems)
}

/// Keeps `saved` at `path` atomically. An empty queue removes the file
/// instead of keeping an empty one. Blocks on two file syncs.
///
/// # Errors
///
/// When the file cannot be written or removed.
pub fn store(path: &Path, saved: &SavedChanges) -> std::io::Result<()> {
    if saved.changes.is_empty() {
        absent_as_none(std::fs::remove_file(path)).map(drop)
    } else {
        let bytes = serde_json::to_vec_pretty(saved).map_err(std::io::Error::other)?;
        write_private(path, &bytes)
    }
}

/// Moves `path` to `<path>.bak`. One generation: a later lossy restore
/// replaces an older backup.
///
/// # Errors
///
/// When the file is there but cannot be moved.
pub fn keep_aside(path: &Path) -> std::io::Result<()> {
    absent_as_none(std::fs::rename(path, aside_path(path))).map(drop)
}

pub fn aside_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    name.into()
}

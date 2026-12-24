//! The queue's file: read once at start, then written by one task after
//! every change. A restore that lost changes keeps the old file aside
//! before the first write replaces it.

mod disk;
#[cfg(test)]
mod tests;

use core::time::Duration;
use std::fs::TryLockError;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crossbeam_channel::Receiver;
use parking_lot::Mutex;
use tokio::runtime::Handle;
use tokio::sync::watch;
use toolbox_config::write_private;
use toolbox_core::{ChangeSet, RestoreError, SavedChanges, domains};
use toolbox_fs::absent_as_none;
use toolbox_state::Snapshot;

use self::disk::Disk;
#[cfg(any(test, feature = "testing"))]
pub use self::disk::Writing;
use super::edit::QueueEdit;
use super::{Looked, NotKeptError};
use crate::waking::{self, Wake};

/// How long the task waits before it tries a write again that a command
/// held up.
const TRY_EVERY: Duration = Duration::from_secs(1);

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
    /// The window closes and cannot wait for a run of minutes. That run
    /// reads the file again before it writes, so it finds the change.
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

    /// What other writers did to the file since the last call.
    pub(super) fn found(&self) -> Vec<QueueEdit> {
        self.disk
            .try_lock()
            .map_or_else(Vec::new, |mut disk| disk.take_found())
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn writing(&self) -> Writing {
        Writing::of(&self.disk)
    }
}

fn start(
    numbered: Numbered,
    path: &Path,
    runtime: &Handle,
    wake: Wake,
    disk: &Arc<Mutex<Disk>>,
) -> (watch::Sender<Numbered>, Receiver<NotKeptError>) {
    let (newest, mut latest) = watch::channel(numbered);
    latest.mark_unchanged();
    let (failed, told) = waking::channel(wake.clone());
    let path = path.to_path_buf();
    let disk = Arc::clone(disk);

    drop(runtime.spawn(async move {
        let mut waits = false;

        loop {
            let changed = latest.changed();
            let open = if waits {
                tokio::time::timeout(TRY_EVERY, changed)
                    .await
                    .map_or(true, |changed| changed.is_ok())
            } else {
                changed.await.is_ok()
            };

            if !open {
                return;
            }

            let (number, queued) = latest.borrow_and_update().clone();
            let target = path.clone();
            let disk = Arc::clone(&disk);
            let writing = move || {
                let mut disk = disk.lock();
                let kept = disk.keep(&target, number, &queued, Locked::Yield);
                (kept, disk.has_found())
            };

            match tokio::task::spawn_blocking(writing).await {
                Ok((kept, found)) => {
                    waits = matches!(kept, Ok(Kept::Waits));
                    if let Err(failure) = kept {
                        tracing::warn!("{failure}");
                        failed.send(failure);
                    }

                    if found {
                        wake.wake();
                    }
                }
                Err(_stopped) => {
                    tracing::warn!("the queue writer stopped");
                    failed.send(stopped(&path));
                    return;
                }
            }
        }
    }));

    (newest, told)
}

fn stopped(path: &Path) -> NotKeptError {
    NotKeptError {
        path: path.to_path_buf(),
        error: std::io::Error::other("the queue writer stopped"),
    }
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
    let problems = match (saved, domains::all()) {
        (Ok(saved), Ok(domains)) => domains.restore(&mut changes, &saved, snapshot),
        (Err(problem), _) => vec![problem],
        (Ok(_), Err(error)) => {
            tracing::error!("the change domains are broken: {error}");
            Vec::new()
        }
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

/// The lock of the queue at `path`, held until the file is dropped. A
/// command holds it from its read to its write, `queue apply` for the
/// whole run. The lock file stays, as removing it would race.
///
/// # Errors
///
/// When the lock file cannot be opened or locked.
#[cfg(any(test, feature = "testing", feature = "selftest"))]
pub fn lock(path: &Path) -> std::io::Result<std::fs::File> {
    toolbox_fs::locked(&lock_path(path))
}

/// Whether a command holds the lock of the queue at `path` now, as
/// `queue apply` does while it runs. The window then neither restores the
/// queue nor applies one, so no change runs twice.
pub fn applied_elsewhere(path: &Path) -> bool {
    let file = match std::fs::File::open(lock_path(path)) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return false,
        Err(error) => {
            tracing::warn!("cannot tell whether a command holds the queue: {error}");
            return false;
        }
    };

    match file.try_lock_shared() {
        Ok(()) => false,
        Err(TryLockError::WouldBlock) => true,
        Err(TryLockError::Error(error)) => {
            tracing::warn!("cannot tell whether a command holds the queue: {error}");
            false
        }
    }
}

pub fn lock_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".lock");
    name.into()
}

pub fn aside_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    name.into()
}

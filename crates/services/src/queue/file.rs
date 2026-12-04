//! The queue's file: read once at start, then written by one task after
//! every change. A restore that lost changes keeps the old file aside
//! before the first write replaces it.

#[cfg(test)]
mod tests;

use core::sync::atomic::{AtomicBool, Ordering};
use std::io::ErrorKind;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crossbeam_channel::Receiver;
use parking_lot::Mutex;
use rustix::fs::{FlockOperation, flock};
use rustix::io::Errno;
use tokio::runtime::Handle;
use tokio::sync::watch;
use toolbox_config::write_private;
use toolbox_core::{ChangeSet, RestoreError, SavedChanges, domains};
use toolbox_state::Snapshot;

use super::NotKeptError;
use crate::waking::{self, Wake};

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
type Numbered = (u64, SavedChanges);

/// What the task and the window's close share.
#[derive(Debug)]
struct Shared {
    /// The window's last write on close keeps the old file aside only
    /// when the task has not done so.
    aside: AtomicBool,
    /// The number of the last snapshot written.
    written: Mutex<u64>,
}

/// The task that writes the file, and what it needs to start once more.
#[derive(Debug)]
pub(super) struct Writer {
    path: PathBuf,
    runtime: Handle,
    wake: Wake,
    newest: watch::Sender<Numbered>,
    failed: Receiver<NotKeptError>,
    shared: Arc<Shared>,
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
        saved: SavedChanges,
        path: PathBuf,
        runtime: &Handle,
        wake: Wake,
        restored: Restored,
    ) -> Self {
        let shared = Arc::new(Shared {
            aside: AtomicBool::new(restored == Restored::Lossy),
            written: Mutex::new(0),
        });

        let (newest, failed) = start((0, saved), &path, runtime, wake.clone(), &shared);

        Self {
            path,
            runtime: runtime.clone(),
            wake,
            newest,
            failed,
            shared,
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
            &self.shared,
        );

        newest.send_modify(|_| {});
        self.newest = newest;
        self.failed = told;
        None
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// Writes `saved` on the calling thread, for the window's close: the
    /// task may not reach the last change before the runtime stops.
    pub(super) fn flush(&self, saved: &SavedChanges) -> Result<(), NotKeptError> {
        let number = self.send(saved.clone());
        in_order(&self.shared.written, number, || {
            write(self.path.clone(), saved, &self.shared.aside)
        })
    }

    /// Hands `saved` to the task under the next number, and returns it.
    pub(super) fn send(&self, saved: SavedChanges) -> u64 {
        let mut number = 0;
        self.newest.send_modify(|(newest, kept)| {
            *newest += 1;
            number = *newest;
            *kept = saved;
        });
        number
    }
}

fn start(
    numbered: Numbered,
    path: &Path,
    runtime: &Handle,
    wake: Wake,
    shared: &Arc<Shared>,
) -> (watch::Sender<Numbered>, Receiver<NotKeptError>) {
    let (newest, mut latest) = watch::channel(numbered);
    latest.mark_unchanged();
    let (failed, told) = waking::channel(wake);
    let path = path.to_path_buf();
    let shared = Arc::clone(shared);

    drop(runtime.spawn(async move {
        while latest.changed().await.is_ok() {
            let (number, queued) = latest.borrow_and_update().clone();
            let target = path.clone();
            let shared = Arc::clone(&shared);
            let writing = move || {
                in_order(&shared.written, number, || {
                    write(target, &queued, &shared.aside)
                })
            };

            match tokio::task::spawn_blocking(writing).await {
                Ok(Ok(())) => {}
                Ok(Err(failure)) => {
                    tracing::warn!("{failure}");
                    failed.send(failure);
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

/// Runs `write` for the snapshot numbered `number` unless one as new was
/// written already. The lock is held through the write, so the task and
/// the window's close never write at once and an older snapshot never
/// lands after a newer one.
fn in_order<E>(
    written: &Mutex<u64>,
    number: u64,
    write: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    let mut last = written.lock();
    if number <= *last {
        return Ok(());
    }

    write()?;
    *last = number;
    drop(last);
    Ok(())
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
    let mut changes = ChangeSet::default();
    let saved = match std::fs::read_to_string(path) {
        Ok(text) => SavedChanges::parse(&text),
        Err(error) if error.kind() == ErrorKind::NotFound => return (changes, Vec::new()),
        Err(error) => Err(RestoreError::NotRead(Arc::new(error))),
    };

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
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            Ok(()) | Err(_) => Ok(()),
        }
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
    match std::fs::rename(path, aside_path(path)) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        moved => moved,
    }
}

/// The lock of the queue at `path`, held until the file is dropped. A
/// command holds it from its read to its write, `queue apply` for the
/// whole run. The lock file stays, as removing it would race.
///
/// # Errors
///
/// When the lock file cannot be opened or locked.
pub fn lock(path: &Path) -> std::io::Result<std::fs::File> {
    lock_with_note(path, || {})
}

/// [`lock`], calling `waits` first when another command holds it.
///
/// # Errors
///
/// When the lock file cannot be opened or locked.
pub fn lock_with_note(path: &Path, waits: impl FnOnce()) -> std::io::Result<std::fs::File> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }

    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(lock_path(path))?;

    match flock(&file, FlockOperation::NonBlockingLockExclusive) {
        Err(error) if error == Errno::WOULDBLOCK => {
            waits();
            flock(&file, FlockOperation::LockExclusive)?;
        }
        taken => taken?,
    }

    Ok(file)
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

    match flock(&file, FlockOperation::NonBlockingLockShared) {
        Ok(()) => false,
        Err(error) if error == Errno::WOULDBLOCK => true,
        Err(error) => {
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

fn write(path: PathBuf, saved: &SavedChanges, aside: &AtomicBool) -> Result<(), NotKeptError> {
    // Taken at once, so a second writer never moves the new file aside.
    if aside.swap(false, Ordering::SeqCst)
        && let Err(error) = keep_aside(&path)
    {
        aside.store(true, Ordering::SeqCst);
        return Err(NotKeptError { path, error });
    }

    store(&path, saved).map_err(|error| NotKeptError { path, error })
}

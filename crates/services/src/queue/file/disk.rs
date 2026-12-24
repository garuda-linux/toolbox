//! The file as this window last saw it. Another window, or a command that
//! cannot reach this one, writes it too. What they changed since then is
//! merged into every write and handed to the window.

use std::io;
use std::path::Path;
#[cfg(any(test, feature = "testing"))]
use std::sync::Arc;

#[cfg(any(test, feature = "testing"))]
use parking_lot::Mutex;
use toolbox_core::{ChangeSet, SavedChanges, domains};
use toolbox_state::Snapshot;

use super::{Kept, Locked, Restored, keep_aside, lock_path, restore, store, text};
use crate::queue::NotKeptError;
use crate::queue::edit::QueueEdit;

#[derive(Debug)]
pub(super) struct Disk {
    /// `None` for a missing file.
    text: Option<String>,
    changes: ChangeSet,
    /// What other writers changed and the window has not taken yet.
    found: Vec<QueueEdit>,
    restored: Restored,
    /// The number of the last snapshot written.
    written: u64,
}

impl Disk {
    /// `changes` were read from `path` a moment ago. What was written since
    /// then is found at once.
    pub(super) fn new(path: &Path, changes: ChangeSet, restored: Restored) -> Self {
        let mut disk = Self {
            text: None,
            changes,
            found: Vec::new(),
            restored,
            written: 0,
        };

        disk.look(path);
        disk
    }

    pub(super) const fn has_found(&self) -> bool {
        !self.found.is_empty()
    }

    pub(super) fn take_found(&mut self) -> Vec<QueueEdit> {
        core::mem::take(&mut self.found)
    }

    /// Notes what another writer changed since the last look or write.
    pub(super) fn look(&mut self, path: &Path) {
        let now = match text(path) {
            Ok(now) => now,
            Err(error) => {
                tracing::warn!("cannot look at {}: {error}", path.display());
                return;
            }
        };

        if now == self.text {
            return;
        }

        let (changes, problems) = now.as_deref().map_or_else(Default::default, |now| {
            restore(path, SavedChanges::parse(now), &Snapshot::default())
        });

        let mut edit = QueueEdit::between(&self.changes, &changes);
        if !problems.is_empty() {
            // What could not be read was not taken back.
            edit.remove.clear();
            self.restored = Restored::Lossy;
        }

        if !edit.is_empty() {
            tracing::info!(
                "another writer took back {} and queued {} changes",
                edit.remove.len(),
                edit.add.len()
            );

            self.found.push(edit);
        }

        self.text = now;
        self.changes = changes;
    }

    /// Writes `changes` with what other writers did unless a snapshot as
    /// new as `number` was written already, so an older snapshot never
    /// lands after a newer one.
    pub(super) fn keep(
        &mut self,
        path: &Path,
        number: u64,
        changes: &ChangeSet,
        locked: Locked,
    ) -> Result<Kept, NotKeptError> {
        self.look(path);
        if number <= self.written {
            return Ok(Kept::Done);
        }

        let failed = |error| NotKeptError {
            path: path.to_path_buf(),
            error,
        };

        // Another writer holds it from its read to its write.
        let _lock = match toolbox_fs::try_locked(&lock_path(path)) {
            Ok(None) if locked == Locked::Yield => return Ok(Kept::Waits),
            Ok(lock) => lock,
            Err(error) => {
                tracing::warn!("cannot lock the queue: {error}");
                None
            }
        };

        self.look(path);
        let merged = self.merged(changes);

        if self.restored == Restored::Lossy {
            self.move_aside(path).map_err(failed)?;
        }

        store(path, &merged.to_saved()).map_err(failed)?;
        self.text = text(path).map_err(failed)?;
        self.changes = merged;
        self.written = number;

        Ok(Kept::Done)
    }

    pub(super) fn move_aside(&mut self, path: &Path) -> io::Result<()> {
        keep_aside(path)?;
        self.restored = Restored::Whole;

        // Else the next look takes the moved file for a cleared queue.
        self.text = None;
        self.changes = ChangeSet::default();

        Ok(())
    }

    fn merged(&self, changes: &ChangeSet) -> ChangeSet {
        let mut merged = changes.clone();
        match domains::all() {
            Ok(domains) => {
                for edit in &self.found {
                    for problem in edit.apply(&mut merged, &domains, &Snapshot::default()) {
                        tracing::warn!("dropped a change of another writer: {problem}");
                    }
                }
            }
            Err(error) => tracing::error!("the change domains are broken: {error}"),
        }

        merged
    }
}

/// A test's hold on the file, as the writer task has it while it writes.
#[cfg(any(test, feature = "testing"))]
#[derive(Debug)]
pub struct Writing(Arc<Mutex<Disk>>);

#[cfg(any(test, feature = "testing"))]
impl Writing {
    pub(super) fn of(disk: &Arc<Mutex<Disk>>) -> Self {
        Self(Arc::clone(disk))
    }

    pub fn hold(&self) -> impl Drop {
        self.0.lock()
    }
}

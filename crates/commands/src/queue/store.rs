//! Where the queue lives for a command: in the running window, which
//! alone writes `changes.json` while it runs, or in that file when no
//! window runs.

#[cfg(test)]
mod tests;

use core::cell::{Cell, OnceCell};
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::sync::Arc;

use tokio::runtime::Handle;
use toolbox_core::{ChangeSet, RegistryError, RestoreError, SAVED_VERSION, SavedChanges, domains};
use toolbox_instance::bus::queue::{Refusal, Window};
use toolbox_services::queue::edit::QueueEdit;
use toolbox_services::queue::{
    Restored, aside_path, keep_aside, lock_path, lock_with_note, read, store,
};
use toolbox_state::Snapshot;

use super::said::changes;
use crate::out::{OutputSettings, warn};

/// Equal when of one kind and read the same, as an I/O error has no
/// equality of its own.
#[derive(Clone, Debug, thiserror::Error)]
pub enum StoreError {
    #[error("the window refused with {}", <&'static str>::from(*.0))]
    Window(Refusal),
    /// The window answered with a queue this build cannot read.
    #[error("{0}")]
    Answer(Arc<serde_json::Error>),
    /// This build could not write its own edit for the window.
    #[error("{0}")]
    Edit(Arc<serde_json::Error>),
    /// `changes.json`, its lock or its backup, for `--verbose`.
    #[error("{}: {error}", path.display())]
    File {
        path: PathBuf,
        error: Arc<io::Error>,
    },
    /// The build's own domains do not fit together, so no queue reads.
    #[error("{0}")]
    Domains(RegistryError),
}

impl PartialEq for StoreError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Window(one), Self::Window(two)) => one == two,
            (Self::File { path: _, error: _ }, Self::File { path: _, error: _ })
            | (Self::Answer(_), Self::Answer(_))
            | (Self::Edit(_), Self::Edit(_)) => self.to_string() == other.to_string(),
            (Self::Domains(one), Self::Domains(two)) => one == two,
            (
                Self::Window(_)
                | Self::Answer(_)
                | Self::Edit(_)
                | Self::File { path: _, error: _ }
                | Self::Domains(_),
                _,
            ) => false,
        }
    }
}

impl Eq for StoreError {}

impl StoreError {
    fn file(path: PathBuf) -> impl FnOnce(io::Error) -> Self {
        move |error| Self::File {
            path,
            error: Arc::new(error),
        }
    }
}

pub(super) trait Store {
    fn in_window(&self) -> bool;

    /// # Errors
    ///
    /// [`StoreError`] when the queue cannot be read.
    fn saved(&self) -> Result<SavedChanges, StoreError>;

    /// # Errors
    ///
    /// [`StoreError`] when the queue did not take the edit.
    fn edit(&self, edit: &QueueEdit) -> Result<(), StoreError>;

    /// Holds the queue for as long as the store lives, from the read to the
    /// write: no other command edits it and no window restores or applies
    /// it meanwhile, so no change runs twice and no count is stale.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the queue cannot be held.
    fn hold(&self) -> Result<(), StoreError>;
}

pub struct File {
    path: PathBuf,
    /// For the warning about changes that could not be restored, in the
    /// form of the command's `--json`.
    settings: OutputSettings,
    /// The lock [`Store::hold`] took. Edits run under it then.
    held: OnceCell<std::fs::File>,
    /// The warning about a lost queue is out, so a read and the edit
    /// after it do not both print it.
    warned: Cell<bool>,
}

struct InWindow {
    pub window: Window,
    pub runtime: Handle,
}

impl Store for File {
    fn in_window(&self) -> bool {
        false
    }

    /// Restored against no system, so the file's every valid change
    /// comes back. A broken file is an empty queue, as for the window.
    fn saved(&self) -> Result<SavedChanges, StoreError> {
        Ok(self.restored().0.to_saved())
    }

    fn edit(&self, edit: &QueueEdit) -> Result<(), StoreError> {
        let domains = domains::all().map_err(StoreError::Domains)?;

        // A second lock beside the held one would wait for itself.
        let _locked = match self.held.get() {
            Some(_held) => None,
            None => Some(
                lock_with_note(&self.path, waits_for_apply)
                    .map_err(StoreError::file(lock_path(&self.path)))?,
            ),
        };

        let (mut changes, restored) = self.restored();

        for problem in edit.apply(&mut changes, &domains, &Snapshot::default()) {
            tracing::warn!("dropped a change for the queue: {problem}");
        }

        if restored == Restored::Lossy {
            keep_aside(&self.path).map_err(StoreError::file(aside_path(&self.path)))?;
        }

        store(&self.path, &changes.to_saved()).map_err(StoreError::file(self.path.clone()))
    }

    fn hold(&self) -> Result<(), StoreError> {
        self.hold_noting(waits_for_apply)
    }
}

impl File {
    pub const fn new(path: PathBuf, settings: OutputSettings) -> Self {
        Self {
            path,
            settings,
            held: OnceCell::new(),
            warned: Cell::new(false),
        }
    }

    /// [`Store::hold`], calling `waits` first when another command holds
    /// the lock.
    fn hold_noting(&self, waits: impl FnOnce()) -> Result<(), StoreError> {
        if self.held.get().is_none() {
            let held = lock_with_note(&self.path, waits)
                .map_err(StoreError::file(lock_path(&self.path)))?;

            self.held.get_or_init(|| held);
        }

        Ok(())
    }

    /// The file's queue. What could not be restored is told in one
    /// `warning:` line, as the next write would lose it unseen.
    fn restored(&self) -> (ChangeSet, Restored) {
        let (changes, problems) = read(&self.path, &Snapshot::default());
        if let Some(line) = self.first_warning(&problems) {
            warn(self.settings, &line);
        }

        (changes, Restored::of(&problems))
    }

    /// The warning for `problems`, once per store.
    fn first_warning(&self, problems: &[RestoreError]) -> Option<String> {
        let line = lost(problems)?;
        (!self.warned.replace(true)).then_some(line)
    }
}

impl Store for InWindow {
    fn in_window(&self) -> bool {
        true
    }

    fn saved(&self) -> Result<SavedChanges, StoreError> {
        let text = self
            .runtime
            .block_on(self.window.changes())
            .map_err(StoreError::Window)?;

        let saved: SavedChanges =
            serde_json::from_str(&text).map_err(|error| StoreError::Answer(Arc::new(error)))?;

        if saved.version == SAVED_VERSION {
            Ok(saved)
        } else {
            Err(StoreError::Window(Refusal::Unsupported))
        }
    }

    fn edit(&self, edit: &QueueEdit) -> Result<(), StoreError> {
        let text = edit
            .to_text()
            .map_err(|error| StoreError::Edit(Arc::new(error)))?;

        self.runtime
            .block_on(self.window.edit(&text))
            .map_err(StoreError::Window)
    }

    /// `queue apply` refuses a window's queue before it holds anything.
    fn hold(&self) -> Result<(), StoreError> {
        Ok(())
    }
}

/// # Errors
///
/// [`StoreError::Window`] when the bus cannot say whether a window runs: the
/// file is then left alone, as the window might be writing it.
pub fn open(
    runtime: &Handle,
    path: PathBuf,
    settings: OutputSettings,
) -> Result<Box<dyn Store>, StoreError> {
    match runtime.block_on(Window::find()) {
        Ok(Some(window)) => Ok(Box::new(InWindow {
            window,
            runtime: runtime.clone(),
        })),
        Ok(None) => Ok(Box::new(File::new(path, settings))),
        Err(error) => {
            tracing::warn!("cannot tell whether the window runs: {error}");
            Err(StoreError::Window(Refusal::NoAnswer))
        }
    }
}

/// The warning for `problems`, `None` when nothing was lost.
fn lost(problems: &[RestoreError]) -> Option<String> {
    let first = problems.first()?;
    let line = match first {
        RestoreError::Version(_) | RestoreError::Unreadable(_) | RestoreError::NotRead(_) => {
            format!("the queued changes could not be restored: {first}")
        }
        RestoreError::UnknownDomain(_)
        | RestoreError::WishMismatch { domain: _ }
        | RestoreError::Malformed {
            domain: _,
            error: _,
        } => format!(
            "{} could not be restored, the log says why",
            changes(problems.len())
        ),
    };

    Some(format!(
        "{line}. The old queue is kept in changes.json.bak once it changes"
    ))
}

/// An edit or `queue apply` waits silently for the lock otherwise, which
/// looks like a hang.
fn waits_for_apply() {
    writeln!(io::stderr(), "waiting for the queue, a queue apply runs").ok();
}

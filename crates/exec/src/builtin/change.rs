use core::fmt::Display;
use std::io;

use toolbox_fs::UnsyncedError;
use toolbox_plan::StepId;
use toolbox_plan::protocol::Outcome;

use crate::apply::EventSink;
use crate::report::{failure, note};
use crate::secure::{SaveError, SystemText};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileChange {
    Written,
    Removed,
    Unchanged,
    /// Written or removed, but a crash may still undo it.
    Unsynced(UnsyncedError),
}

/// Only a file that is as it was stays an error.
pub(super) fn saved(result: Result<FileChange, SaveError>) -> io::Result<FileChange> {
    match result {
        Ok(change) => Ok(change),
        Err(SaveError::Unsynced(error)) => Ok(FileChange::Unsynced(error)),
        Err(SaveError::NotWritten(error)) => Err(error),
    }
}

pub(super) fn rewritten(
    current: SystemText,
    wanted: &str,
    backup: Option<&str>,
) -> io::Result<FileChange> {
    rewritten_with(current, wanted, |current| {
        current.replace(wanted, backup).map(|_| FileChange::Written)
    })
}

/// What `write` did, or [`FileChange::Unchanged`] without a call when
/// `wanted` is what the file holds already. A missing file counts as empty.
pub(super) fn rewritten_with(
    current: SystemText,
    wanted: &str,
    write: impl FnOnce(SystemText) -> Result<FileChange, SaveError>,
) -> io::Result<FileChange> {
    if wanted == current.text().unwrap_or_default() {
        return Ok(FileChange::Unchanged);
    }

    saved(write(current))
}

/// A file that was already as wanted skips, so the Console shows that
/// nothing changed.
pub(super) fn changed(
    step: StepId,
    sink: &mut dyn EventSink,
    file: &str,
    result: Result<FileChange, impl Display>,
) -> Outcome {
    match result {
        Ok(FileChange::Written) => note(step, sink, format!("wrote {file}"), Outcome::Succeeded),
        Ok(FileChange::Removed) => note(step, sink, format!("removed {file}"), Outcome::Succeeded),
        Ok(FileChange::Unchanged) => note(
            step,
            sink,
            format!("{file} is already as wanted"),
            Outcome::Skipped,
        ),
        Ok(FileChange::Unsynced(error)) => failure(step, sink, unsynced(file, error)),
        Err(error) => failure(step, sink, format!("cannot change {file}: {error}")),
    }
}

pub(super) fn unsynced(file: &str, error: UnsyncedError) -> String {
    format!(
        "{file} is changed, but may not survive a power loss, \
         as its folder could not be synced: {error}"
    )
}

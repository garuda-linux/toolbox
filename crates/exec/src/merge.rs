//! Resolving a copy as root. Trusted only when pacman's database lists
//! its file as a backup file. No symlinks, and both files unchanged.

#[cfg(test)]
mod tests;

use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::RenameFlags;
use toolbox_plan::procedure::{Command, Program};
use toolbox_plan::protocol::{Failure, Outcome};
use toolbox_plan::{
    COPY_SUFFIXES, ConfigFilePath, ConfigText, FetchRefusal, MergeCopy, MergeResolve,
    PACKAGE_FILES, PACMAN_LOCAL, Resolution, SNAPPER_ROOT_CONFIG, StepId, lists_backup,
};

use crate::apply::EventSink;
use crate::config_file::{ReadError, Replaced, WriteError, open_folder, read_text, write_real};
use crate::report::{failure, note};
use crate::secure::{self, Regular, UnreadableError};

/// Far above the longest list a package has, `linux-firmware`'s.
const MAX_FILES_LIST_BYTES: usize = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolved {
    Removed,
    Moved,
    Written,
}

#[derive(Debug, thiserror::Error)]
pub enum MergeError {
    #[error("pacman lists no backup file of that name")]
    NoBackup,
    #[error(transparent)]
    Write(#[from] WriteError),
    #[error("the syntax check did not accept the new text")]
    Refused(Outcome),
    #[error("the file was written, but removing its copy failed: {0}")]
    CopyStays(io::Error),
    #[error("both files are settled, but their folder could not be synced: {cause}")]
    Unsynced { done: Resolved, cause: io::Error },
}

impl From<io::Error> for MergeError {
    fn from(error: io::Error) -> Self {
        Self::Write(error.into())
    }
}

impl From<ReadError> for MergeError {
    fn from(error: ReadError) -> Self {
        Self::Write(error.into())
    }
}

/// Whether a package's `files` list below `root` names `original` as a
/// backup file. A package whose list cannot be read counts as not naming it.
///
/// # Errors
///
/// When the database folder cannot be opened or listed.
pub fn is_backup(root: &Path, original: &ConfigFilePath) -> io::Result<bool> {
    let local = secure::open_dir(root, Path::new(PACMAN_LOCAL))?;

    for entry in secure::entries(&local)? {
        let Ok(name) = entry.to_str() else {
            continue;
        };

        let files = match files_list(root, name) {
            Ok(files) => files,
            Err(UnreadableError::Missing) => continue,
            Err(error) => {
                tracing::warn!("the backup files of {name} are not known: {error}");
                continue;
            }
        };

        if lists_backup(&String::from_utf8_lossy(&files.content), original) {
            return Ok(true);
        }
    }

    Ok(false)
}

/// Missing also for `ALPM_DB_VERSION`, the one entry that is no folder.
fn files_list(root: &Path, package: &str) -> Result<Regular, UnreadableError> {
    let absent = [io::ErrorKind::NotFound, io::ErrorKind::NotADirectory];
    let folder =
        secure::open_dir(root, &Path::new(PACMAN_LOCAL).join(package)).map_err(|error| {
            if absent.contains(&error.kind()) {
                UnreadableError::Missing
            } else {
                UnreadableError::Failed(error)
            }
        })?;

    secure::read_regular(&folder, PACKAGE_FILES, MAX_FILES_LIST_BYTES)
}

/// Whether `fetch` may hand out `path` although no catalog entry names
/// it: a copy of a backup file, or a backup file with a copy beside it.
///
/// # Errors
///
/// Like [`is_backup`]. Nothing may be handed out then.
pub fn is_fetchable(root: &Path, path: &ConfigFilePath) -> io::Result<bool> {
    let copy = MergeCopy::new(path.as_str());
    let original = match &copy {
        Ok(copy) => copy.original(),
        Err(_no_copy) if has_copy(root, path) => path,
        Err(_no_copy) => return Ok(false),
    };

    is_backup(root, original)
}

/// Where snapper is installed and has a configuration of `/` below `root`.
pub fn snapshot(root: &Path) -> Option<Command> {
    let installed = Program::Snapper.below(root).is_file();
    let configured = root.join(SNAPPER_ROOT_CONFIG).is_file();

    (installed && configured).then(toolbox_plan::merge_snapshot)
}

/// # Errors
///
/// [`MergeError`] when the resolve is refused, leaving both files untouched.
/// [`WriteError::Unsynced`] and [`MergeError::CopyStays`] when the file was
/// written and a later part failed. [`MergeError::Unsynced`] when all is
/// done and only the last sync failed.
pub fn resolve(
    root: &Path,
    merge: &MergeResolve,
    check: impl FnOnce(&Command, &ConfigText) -> Outcome,
) -> Result<Resolved, MergeError> {
    if !is_backup(root, merge.copy().original())? {
        return Err(MergeError::NoBackup);
    }

    resolve_pair(root, merge, check)
}

pub fn execute(
    root: &Path,
    step: StepId,
    merge: &MergeResolve,
    sink: &mut dyn EventSink,
    check: impl FnOnce(&Command, &ConfigText, &mut dyn EventSink) -> Outcome,
) -> Outcome {
    let resolved = resolve(root, merge, |command, text| {
        check(command, text, &mut *sink)
    });

    report(step, merge.copy(), resolved, sink)
}

fn report(
    step: StepId,
    merged: &MergeCopy,
    resolved: Result<Resolved, MergeError>,
    sink: &mut dyn EventSink,
) -> Outcome {
    match resolved {
        Ok(done) => note(step, sink, done_text(merged, done), Outcome::Succeeded),
        Err(error) => {
            let said = error_text(merged, &error);

            match error {
                MergeError::Refused(outcome) => note(step, sink, said, outcome),
                MergeError::NoBackup
                | MergeError::Write(_)
                | MergeError::CopyStays(_)
                | MergeError::Unsynced { done: _, cause: _ } => failure(step, sink, said),
            }
        }
    }
}

fn done_text(merged: &MergeCopy, done: Resolved) -> String {
    let copy = merged.path();
    let original = merged.original();

    match done {
        Resolved::Removed => format!("removed {copy}"),
        Resolved::Moved => format!("moved {copy} to {original}"),
        Resolved::Written => format!("{}, and removed {copy}", wrote(original)),
    }
}

fn error_text(merged: &MergeCopy, error: &MergeError) -> String {
    let copy = merged.path();
    let original = merged.original();

    match error {
        MergeError::NoBackup => {
            format!("pacman lists no backup file {original}, so {copy} stays")
        }
        MergeError::Write(WriteError::Changed) => format!(
            "{copy} or {original} changed since they were compared, so both stay as they are"
        ),
        MergeError::Refused(outcome) => {
            let verdict = if matches!(
                outcome,
                Outcome::Failed {
                    cause: Failure::ExitCode { code: _ },
                    cleanup_failed: _
                }
            ) {
                "refused"
            } else {
                "did not check"
            };

            format!("visudo {verdict} the new text of {original}, so both files stay as they are")
        }
        MergeError::Write(WriteError::Unsynced(error)) => format!(
            "{}, but its folder could not be synced: {error}. {copy} stays",
            wrote(original)
        ),
        MergeError::CopyStays(error) => {
            format!("{}, but removing {copy} failed: {error}", wrote(original))
        }
        MergeError::Unsynced { done, cause } => format!(
            "{}, but the folder could not be synced: {cause}",
            done_text(merged, *done)
        ),
        MergeError::Write(WriteError::Failed(error)) => format!("cannot resolve {copy}: {error}"),
        MergeError::Write(WriteError::Refused(_) | WriteError::NotWritable { real: _ }) => {
            format!("{copy} cannot be resolved: {error}")
        }
    }
}

fn wrote(original: &ConfigFilePath) -> String {
    format!(
        "wrote {original}, the previous version is /{}",
        original.backup()
    )
}

fn resolve_pair(
    root: &Path,
    merge: &MergeResolve,
    check: impl FnOnce(&Command, &ConfigText) -> Outcome,
) -> Result<Resolved, MergeError> {
    let (folder, copy_name) = merge.copy().path().split();
    let (_, name) = merge.copy().original().split();
    let dir = open_folder(root, folder)?;
    let (copied, _) = read_text(&dir, copy_name)?;
    let current = match read_text(&dir, name) {
        Ok((current, _)) => Some(current),
        Err(ReadError::Refused(FetchRefusal::Missing)) => None,
        Err(error) => return Err(error.into()),
    };

    if copied.fingerprint() != merge.choice().copy {
        return Err(WriteError::Changed.into());
    }

    let wanted = match &merge.choice().resolution {
        Resolution::KeepCurrent { current: _ } => None,
        Resolution::TakeCopy { current: _ } => Some(&copied),
        Resolution::Merged { text, current: _ } => Some(text),
    };

    // A run that was cut off wrote the file and left the copy.
    if wanted.is_some() && current.as_ref() == wanted {
        secure::unlink(&dir, copy_name)?;
        return synced(&dir, Resolved::Removed);
    }

    if current.as_ref().map(ConfigText::fingerprint) != merge.choice().resolution.current() {
        return Err(WriteError::Changed.into());
    }

    let Some(wanted) = wanted else {
        secure::unlink(&dir, copy_name)?;
        return synced(&dir, Resolved::Removed);
    };

    if let Some(command) = merge.syntax_check() {
        let outcome = check(&command, wanted);

        if outcome != Outcome::Succeeded {
            return Err(MergeError::Refused(outcome));
        }
    }

    let Some(mark) = merge.choice().resolution.current() else {
        rustix::fs::renameat_with(&dir, copy_name, &dir, name, RenameFlags::NOREPLACE)
            .map_err(io::Error::from)?;
        return synced(&dir, Resolved::Moved);
    };

    match write_real(root, merge.copy().original(), wanted, mark)? {
        Replaced::Written => {
            secure::unlink(&dir, copy_name).map_err(MergeError::CopyStays)?;
            synced(&dir, Resolved::Written)
        }
        Replaced::Unchanged => {
            secure::unlink(&dir, copy_name)?;
            synced(&dir, Resolved::Removed)
        }
    }
}

fn synced(dir: &OwnedFd, done: Resolved) -> Result<Resolved, MergeError> {
    rustix::fs::fsync(dir).map_err(|error| MergeError::Unsynced {
        done,
        cause: error.into(),
    })?;

    Ok(done)
}

fn has_copy(root: &Path, path: &ConfigFilePath) -> bool {
    let (folder, name) = path.split();

    open_folder(root, folder).is_ok_and(|dir| {
        COPY_SUFFIXES
            .iter()
            .any(|(suffix, _)| secure::is_regular(&dir, &format!("{name}{suffix}")))
    })
}

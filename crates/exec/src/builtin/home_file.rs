//! The write-back of an edited file in the user's home. It runs as the
//! user, so the kernel's permissions keep it to what the user may change.
//! Like a save of a root-owned file it keeps the old version and writes
//! only while the file is still the version the edit started from.

#[cfg(test)]
mod tests;

use std::fs::DirBuilder;
use std::io;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::Path;

use rustix::fs::{Access, AtFlags, CWD, accessat};
use toolbox_fs::{Mode, Permissions, Replace, UnsyncedError};
use toolbox_plan::{Fingerprint, HomeWrite, MAX_CONFIG_BYTES};

use super::FileChange;
use super::user_config::{replace, resolve};

/// Backups stay readable by the user alone: config files may hold keys.
const BACKUP: Replace<'static> = Replace::new(Permissions::Exactly(Mode::RUSR.union(Mode::WUSR)));
const BACKUP_FOLDER_MODE: u32 = 0o700;

#[derive(Debug, thiserror::Error)]
pub enum HomeFileError {
    #[error("the file changed since it was read, so nothing was written")]
    Changed,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Replaces the file `write` names below `home` and keeps its old text in
/// the backup folder.
///
/// # Errors
///
/// When the file is missing, changed since it was read, or cannot be
/// read or written.
pub fn write_home_file(home: &Path, write: &HomeWrite) -> Result<FileChange, HomeFileError> {
    let target = resolve(&home.join(write.path.as_str()))?;
    let current = toolbox_fs::read_whole(&target, MAX_CONFIG_BYTES)?;

    if Fingerprint::of(&current) != write.original {
        return Err(HomeFileError::Changed);
    }

    // The new text goes to a file beside the target first, so a folder the
    // user cannot write, such as `/etc` behind a link, fails before the
    // old text is kept as a backup.
    let beside = target.parent().unwrap_or(home);
    accessat(CWD, beside, Access::WRITE_OK, AtFlags::EACCESS).map_err(io::Error::from)?;

    let backup = home.join(write.backup());
    if let Some(folder) = backup.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(BACKUP_FOLDER_MODE)
            .create(folder)?;
    }

    toolbox_fs::replace(&backup, &current, &BACKUP)?
        .synced()
        .map_err(|UnsyncedError(error)| io::Error::from(error))?;

    Ok(replace(&target, write.content.as_str().as_bytes())?)
}

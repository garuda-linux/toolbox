#[cfg(test)]
mod tests;

use std::io;
use std::os::fd::OwnedFd;

use rustix::fs::Mode;
use toolbox_fs::{Backup, Permissions, Replace, UnsyncedError};

use super::{plain_name, unlink};

const READABLE_BY_ALL: Mode = Mode::RUSR
    .union(Mode::WUSR)
    .union(Mode::RGRP)
    .union(Mode::ROTH);

/// A system file the helper writes: mode 0644 whatever the umask, so
/// pacman run as any user can read it.
const SYSTEM_FILE: Replace<'static> = Replace::new(Permissions::Exactly(READABLE_BY_ALL));

/// FAT refuses `chmod` under a `fmask`, so its mount decides the mode.
const ESP_FILE: Replace<'static> = Replace::new(Permissions::Umask(READABLE_BY_ALL));

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// The file is as it was.
    #[error(transparent)]
    NotWritten(#[from] io::Error),
    /// The file is changed. No `#[from]`, as the failed sync of a backup is
    /// none of the file.
    #[error("the file is changed, but its folder could not be synced: {0}")]
    Unsynced(UnsyncedError),
}

/// Removes `names` from `dir` in their order, whatever they hold, and syncs
/// the folder once after the last. A symlink is removed itself, never its
/// target. Returns whether there was something to remove.
///
/// # Errors
///
/// When a name exists but cannot be removed. The names before it are already
/// gone and not synced, the names after it stay.
pub fn remove_unread(dir: &OwnedFd, names: &[&str]) -> Result<bool, SaveError> {
    let mut removed = false;

    for name in names {
        removed |= unlink(dir, name)?;
    }

    if removed {
        rustix::fs::fsync(dir).map_err(|error| SaveError::Unsynced(UnsyncedError(error)))?;
    }

    Ok(removed)
}

/// Replaces `name` in `dir` with `content` as a [`SYSTEM_FILE`], whatever it
/// holds, keeping the old file as `backup` when one is named.
///
/// # Errors
///
/// When the write or the sync of the folder fails.
pub fn replace_unread(
    dir: &OwnedFd,
    name: &str,
    content: &[u8],
    backup: Option<&str>,
) -> Result<Backup, SaveError> {
    plain_name(name)?;
    backup.map_or(Ok(()), plain_name)?;

    let how = backup.map_or(SYSTEM_FILE, |backup| SYSTEM_FILE.with_backup(backup));

    toolbox_fs::replace_at(dir, name, content, &how)?
        .synced()
        .map_err(SaveError::Unsynced)
}

/// FAT has no hard links, so `old` becomes the backup as a copy.
///
/// # Errors
///
/// When a write or the sync of the folder fails.
pub fn replace_esp_file(
    dir: &OwnedFd,
    name: &str,
    content: &[u8],
    backup: Option<(&str, &[u8])>,
) -> Result<(), SaveError> {
    plain_name(name)?;

    if let Some((backup, old)) = backup {
        plain_name(backup)?;
        toolbox_fs::replace_at(dir, backup, old, &ESP_FILE)?
            .synced()
            .map_err(|UnsyncedError(error)| io::Error::from(error))?;
    }

    toolbox_fs::replace_at(dir, name, content, &ESP_FILE)?
        .synced()
        .map(drop)
        .map_err(SaveError::Unsynced)
}

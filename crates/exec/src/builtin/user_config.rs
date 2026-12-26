//! Edits of config files in the user's home. They run as the user, so the
//! kernel's permissions already keep them to what the user may change.
//! Symlinks are followed like any program of the user would: dotfile
//! managers link `~/.config` files, and replacing such a link with a plain
//! file would cut it off. Only a removal takes the link itself. The write
//! itself is atomic and keeps the mode.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::{fs, io};

use toolbox_fs::{Mode, Permissions, Replace, absent_as_none, read_whole};
use toolbox_plan::{MAX_CONFIG_BYTES, Rewrite, Toggle, UserConfigEdit};

use super::FileChange;

/// New files get what the user's umask leaves of this, like a file saved
/// by an editor.
const NEW_FILE: Replace<'static> = Replace::new(Permissions::Umask(
    Mode::RUSR
        .union(Mode::WUSR)
        .union(Mode::RGRP)
        .union(Mode::WGRP)
        .union(Mode::ROTH)
        .union(Mode::WOTH),
));

/// # Errors
///
/// When the file cannot be read or written, or the edit refuses its
/// content (not text, not a JSON object).
pub fn edit_user_config(
    home: &Path,
    edit: &UserConfigEdit,
    wish: Toggle,
) -> io::Result<FileChange> {
    let path = home.join(edit.path().as_str());
    let target = resolve(&path)?;
    let current = absent_as_none(read_whole(&target, MAX_CONFIG_BYTES))?;
    let rewrite = edit
        .rewrite(current.as_deref(), wish)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;

    match rewrite {
        Rewrite::Unchanged => Ok(FileChange::Unchanged),
        Rewrite::Remove => {
            // The link itself: its target may be shared, and a link to nothing
            // is refused by the next edit.
            fs::remove_file(&path)?;
            Ok(FileChange::Removed)
        }
        Rewrite::Write(content) => replace(&target, content.as_bytes()),
    }
}

pub(super) fn replace(target: &Path, content: &[u8]) -> io::Result<FileChange> {
    let written = toolbox_fs::replace(target, content, &NEW_FILE.keeping_mode())?;

    Ok(written
        .synced()
        .map_or_else(FileChange::Unsynced, |_| FileChange::Written))
}

/// The file a symlink points to, so the link stays. A dangling link is
/// refused: where it should lead is not for the toolbox to guess.
pub(super) fn resolve(path: &Path) -> io::Result<PathBuf> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => fs::canonicalize(path),
        Ok(_) => Ok(path.to_path_buf()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path.to_path_buf()),
        Err(error) => Err(error),
    }
}

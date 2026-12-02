//! The private folder with the copy of a config file the user edits. It
//! may hold what only root can read (`/etc/sudoers`), so folder and file
//! are for the user alone, and the copy goes when the edit ends.

#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use toolbox_plan::{
    ConfigText, EDIT_FOLDER, EditCopy, InvalidConfigTextError, InvalidEditCopyError,
    MAX_CONFIG_BYTES,
};

/// The last part of [`EDIT_FOLDER`].
const EDIT_NAME: &str = "edit";

const FOLDER_MODE: u32 = 0o700;
const FILE_MODE: u32 = 0o600;

/// What the dry run's stand-in for an editor adds, so the self-test has
/// a change to review without running a program.
const STAND_IN_LINE: &str = "# Edited by the dry run of Garuda Toolbox\n";

#[derive(Debug, thiserror::Error)]
pub enum EditFolderError {
    #[error("no folder for the copy: neither XDG_RUNTIME_DIR nor a home is set")]
    NoFolder,
    #[error("the edit folder is a link")]
    Linked,
    #[error("the edit folder is no text")]
    NotText,
    #[error("the copy's path is refused")]
    Refused(#[source] InvalidEditCopyError),
    #[error("the copy is not in the edit folder")]
    Outside,
    #[error(transparent)]
    Io(Arc<io::Error>),
}

impl From<io::Error> for EditFolderError {
    fn from(error: io::Error) -> Self {
        Self::Io(Arc::new(error))
    }
}

/// `<base>/garuda-toolbox/edit`, mode 0700.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditFolder {
    /// `None` without a runtime folder and a home, where no copy is made.
    dir: Option<PathBuf>,
}

impl EditFolder {
    /// Below `$XDG_RUNTIME_DIR`, which is the user's alone, kept in memory
    /// and emptied at logout. Without one, `edit` in the app's own cache
    /// folder `app_cache` (`~/.cache/garuda-toolbox`), and none without that.
    #[must_use = "the folder is only named, nothing is created"]
    pub fn from_env<F>(lookup: F, app_cache: Option<&Path>) -> Self
    where
        F: Fn(&str) -> Option<OsString>,
    {
        lookup("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute() && path.is_dir())
            .map_or_else(
                || Self {
                    dir: app_cache.map(|cache| cache.join(EDIT_NAME)),
                },
                |runtime| Self::new(&runtime),
            )
    }

    #[must_use = "the folder is only named, nothing is created"]
    pub fn new(base: &Path) -> Self {
        Self {
            dir: Some(base.join(EDIT_FOLDER)),
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    fn dir(&self) -> Result<&Path, EditFolderError> {
        self.path().ok_or(EditFolderError::NoFolder)
    }

    /// Removes every copy. For the start of the app and of an edit: a
    /// copy left by a crash must not stay around.
    ///
    /// # Errors
    ///
    /// When a file cannot be removed. A missing folder is fine.
    pub fn clear(&self) -> Result<(), EditFolderError> {
        let Some(dir) = self.path() else {
            return Ok(());
        };

        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
        };

        for entry in entries {
            fs::remove_file(entry?.path())?;
        }

        Ok(())
    }

    /// Writes `text` as the only copy, named `name` so editors pick their
    /// syntax by it. Folder 0700, file 0600, nothing followed or reused.
    ///
    /// # Errors
    ///
    /// When there is no folder, the folder is a symlink or cannot be made
    /// private, the name is no plain file name, or the write fails.
    pub fn create(&self, name: &str, text: &ConfigText) -> Result<EditCopy, EditFolderError> {
        let dir = self.dir()?;

        DirBuilder::new()
            .recursive(true)
            .mode(FOLDER_MODE)
            .create(dir)?;

        if fs::symlink_metadata(dir)?.file_type().is_symlink() {
            return Err(EditFolderError::Linked);
        }

        fs::set_permissions(dir, Permissions::from_mode(FOLDER_MODE))?;
        self.clear()?;

        let copy = dir
            .join(name)
            .to_str()
            .ok_or(EditFolderError::NotText)
            .and_then(|path| EditCopy::new(path).map_err(EditFolderError::Refused))?;

        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(FILE_MODE)
            .open(copy.as_str())?;

        file.write_all(text.as_str().as_bytes())?;
        file.sync_all()?;
        Ok(copy)
    }

    /// What the copy holds now.
    ///
    /// # Errors
    ///
    /// When the copy cannot be read, or the editor left something that is
    /// no text or too large to write back.
    pub fn read(
        &self,
        copy: &EditCopy,
    ) -> Result<Result<ConfigText, InvalidConfigTextError>, EditFolderError> {
        self.owned(copy)?;
        let file = File::open(copy.as_str())?;

        let bytes = toolbox_fs::read_capped::<Vec<u8>>(file, MAX_CONFIG_BYTES)?;

        Ok(bytes.map_or(
            Err(InvalidConfigTextError::TooLarge {
                max: MAX_CONFIG_BYTES,
            }),
            ConfigText::from_bytes,
        ))
    }

    /// Removes the copy. A missing one is fine.
    ///
    /// # Errors
    ///
    /// When the copy cannot be removed.
    pub fn remove(&self, copy: &EditCopy) -> Result<(), EditFolderError> {
        self.owned(copy)?;

        match fs::remove_file(copy.as_str()) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// Plays the editor in a dry run: appends one comment line.
    ///
    /// # Errors
    ///
    /// When the copy cannot be written.
    pub fn stand_in_edit(&self, copy: &EditCopy) -> Result<(), EditFolderError> {
        self.owned(copy)?;

        OpenOptions::new()
            .append(true)
            .open(copy.as_str())?
            .write_all(STAND_IN_LINE.as_bytes())?;
        Ok(())
    }

    fn owned(&self, copy: &EditCopy) -> Result<(), EditFolderError> {
        if Path::new(copy.as_str()).parent() == Some(self.dir()?) {
            Ok(())
        } else {
            Err(EditFolderError::Outside)
        }
    }
}

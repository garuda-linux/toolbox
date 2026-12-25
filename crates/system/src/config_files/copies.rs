//! The private folder with the copies of the config files the user edits.
//! They may hold what only root can read (`/etc/sudoers`), so folders and
//! files are for the user alone, and a copy goes when its edit ends.
//!
//! Each edit has a folder of its own. An editor keeps its recovery file
//! by the path, so with one path for every edit it would offer a crash's
//! leftovers for a fresh copy.

#[cfg(test)]
mod tests;

use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, DirEntry, File, OpenOptions, Permissions};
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

/// Beside a kept copy, with the id of the boot it was kept in.
const KEPT_MARK: &str = ".kept";
const BOOT_ID: &str = "/proc/sys/kernel/random/boot_id";

const FOLDER_MODE: u32 = 0o700;
const FILE_MODE: u32 = 0o600;

/// What the dry run's stand-in for an editor adds, so the self-test has
/// a change to review without running a program.
const STAND_IN_LINE: &str = "# Edited by the dry run of Garuda Toolbox\n";

#[derive(Debug, thiserror::Error)]
pub enum EditFolderError {
    #[error("no folder for the copy: neither XDG_RUNTIME_DIR nor a home is set")]
    NoFolder,
    #[error("the edit folder {} is a link", .0.display())]
    Linked(PathBuf),
    #[error("the edit folder {} cannot be used: {error}", dir.display())]
    Unusable { dir: PathBuf, error: Arc<io::Error> },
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

/// `<base>/garuda-toolbox/edit`, mode 0700, with one folder per edit named
/// `<pid>-<random>` by the process that made it.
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

    /// Removes the copies nobody needs: those of processes that are gone,
    /// as after a crash. One of a running edit stays, also in another
    /// process, and one that was [kept](Self::keep) stays until the next
    /// login, or without a runtime folder until the next start. One that
    /// cannot be removed, or may be a kept one, stays with a warning in the
    /// log.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read. A missing one is fine.
    pub fn clear(&self) -> Result<(), EditFolderError> {
        self.clear_where(|maker| maker.is_none_or(|pid| !runs(pid)))
    }

    /// [`Self::clear`] with the copies of this process, which ends.
    ///
    /// # Errors
    ///
    /// As [`Self::clear`].
    pub fn clear_at_end(&self) -> Result<(), EditFolderError> {
        self.clear_where(|maker| maker.is_none_or(|pid| pid == std::process::id() || !runs(pid)))
    }

    fn clear_where(&self, gone: impl Fn(Option<u32>) -> bool) -> Result<(), EditFolderError> {
        let Some(dir) = self.path() else {
            return Ok(());
        };

        let Some(entries) = toolbox_fs::absent_as_none(fs::read_dir(dir)).map_err(unusable(dir))?
        else {
            return Ok(());
        };

        for entry in entries {
            let entry = entry.map_err(unusable(dir))?;
            if let Err(error) = clear_entry(&entry, &gone) {
                tracing::warn!("the old copy {} stays: {error}", entry.path().display());
            }
        }

        Ok(())
    }

    /// Writes `text` to a copy in a new folder, named `name` so editors
    /// pick their syntax by it. Folders 0700, file 0600, nothing followed
    /// or reused.
    ///
    /// # Errors
    ///
    /// When there is no folder, the folder is a symlink or cannot be made
    /// private, the name is no plain file name, or the write fails. An old
    /// copy that cannot be removed is none, see [`Self::clear`].
    pub fn create(&self, name: &str, text: &ConfigText) -> Result<EditCopy, EditFolderError> {
        let dir = self.dir()?;

        DirBuilder::new()
            .recursive(true)
            .mode(FOLDER_MODE)
            .create(dir)
            .map_err(unusable(dir))?;

        if fs::symlink_metadata(dir)
            .map_err(unusable(dir))?
            .file_type()
            .is_symlink()
        {
            return Err(EditFolderError::Linked(dir.to_owned()));
        }

        fs::set_permissions(dir, Permissions::from_mode(FOLDER_MODE)).map_err(unusable(dir))?;
        self.clear()?;

        let own = tempfile::Builder::new()
            .prefix(&format!("{}-", std::process::id()))
            .permissions(Permissions::from_mode(FOLDER_MODE))
            .tempdir_in(dir)?;

        let copy = own
            .path()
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

        // Kept from here on: the edit's end removes it.
        _ = own.keep();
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
        toolbox_fs::require_regular(Path::new(copy.as_str()))?;
        let file = File::open(copy.as_str())?;

        let bytes = toolbox_fs::read_capped::<Vec<u8>>(file, MAX_CONFIG_BYTES)?;

        Ok(bytes.map_or(
            Err(InvalidConfigTextError::TooLarge {
                max: MAX_CONFIG_BYTES,
            }),
            ConfigText::from_bytes,
        ))
    }

    /// Keeps the copy past the end of its edit, as it holds one that was
    /// not saved.
    ///
    /// # Errors
    ///
    /// When it cannot be marked. The next start of the app removes it then.
    pub fn keep(&self, copy: &EditCopy) -> Result<(), EditFolderError> {
        let own = self.owned(copy)?;

        // An editor may have closed the folder, which would keep the user
        // from the edit and the next clean-up from the folder.
        fs::set_permissions(own, Permissions::from_mode(FOLDER_MODE))?;

        let boot = fs::read_to_string(BOOT_ID)?;

        let mut mark = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(FILE_MODE)
            .open(own.join(KEPT_MARK))?;

        mark.write_all(boot.as_bytes())?;
        Ok(())
    }

    /// Removes the copy with its folder and what the editor left beside
    /// it. A missing one is fine.
    ///
    /// # Errors
    ///
    /// When the copy cannot be removed.
    pub fn remove(&self, copy: &EditCopy) -> Result<(), EditFolderError> {
        toolbox_fs::absent_as_none(fs::remove_dir_all(self.owned(copy)?))?;
        Ok(())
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

    /// The folder of the copy's edit, when it is one of these.
    fn owned<'copy>(&self, copy: &'copy EditCopy) -> Result<&'copy Path, EditFolderError> {
        let dir = self.dir()?;

        Path::new(copy.as_str())
            .parent()
            .filter(|own| own.parent() == Some(dir))
            .ok_or(EditFolderError::Outside)
    }
}

fn unusable(dir: &Path) -> impl FnOnce(io::Error) -> EditFolderError {
    |error| EditFolderError::Unusable {
        dir: dir.to_owned(),
        error: Arc::new(error),
    }
}

fn clear_entry(entry: &DirEntry, gone: impl Fn(Option<u32>) -> bool) -> io::Result<()> {
    let path = entry.path();

    if !entry.file_type()?.is_dir() {
        return fs::remove_file(path);
    }

    if gone(maker(&entry.file_name())) && !is_kept(&path)? {
        fs::remove_dir_all(path)?;
    }

    Ok(())
}

/// The process that made the edit's folder of this name.
fn maker(name: &OsStr) -> Option<u32> {
    let (pid, _) = name.to_str()?.split_once('-')?;
    pid.parse().ok()
}

/// Also when nobody can tell, so the copy stays.
fn runs(pid: u32) -> bool {
    Path::new("/proc")
        .join(pid.to_string())
        .try_exists()
        .unwrap_or(true)
}

/// Kept since this start of the system. The runtime folder is gone with a
/// logout, the cache folder is not.
///
/// An error means that nobody can tell, so the copy must stay.
fn is_kept(own: &Path) -> io::Result<bool> {
    match toolbox_fs::read_regular(&own.join(KEPT_MARK)) {
        Ok(mark) => Ok(mark == fs::read_to_string(BOOT_ID)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

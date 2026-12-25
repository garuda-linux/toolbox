//! Reading and replacing the config files the Config Files page edits.
//! The helper does both as root, the app reads with the same code as the
//! user, so both refuse the same files. `resolve` follows symlinks once,
//! to the real path. From there only regular text files of a sane size
//! pass, and a file is replaced only while it still is the version the
//! edit started from.

mod resolve;
#[cfg(test)]
mod tests;
mod write;

use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;

use resolve::{UnresolvedError, resolve};
use rustix::fs::{AtFlags, FileType};
use toolbox_plan::{
    ConfigFilePath, ConfigText, FetchRefusal, InvalidConfigTextError, MAX_CONFIG_BYTES,
};
use toolbox_text::OutsideText;
use write::refusal_text;
pub use write::{Replaced, WriteError, execute, write_real};

use crate::secure::{self, Attributes, UnreadableError};

/// More files than any config folder holds. A longer listing is cut.
pub const MAX_FOLDER_FILES: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    File {
        link: Option<ConfigFilePath>,
    },
    /// Sorted names of its regular files.
    Folder {
        files: Vec<String>,
        link: Option<ConfigFilePath>,
    },
    /// A symlink to nothing the toolbox edits: where it leads as far as
    /// it could be followed, and why that is not edited.
    Link {
        target: OutsideText,
        reason: FetchRefusal,
    },
    Missing,
    /// A folder on the way may not be entered by this user.
    Hidden,
    /// A FIFO, socket or device.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigRead {
    pub path: ConfigFilePath,
    pub content: ConfigText,
}

#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error("{}", refusal_text(*.0))]
    Refused(FetchRefusal),
    /// Reading failed, for the app usually because only root may.
    #[error("{0}")]
    Failed(io::Error),
}

impl From<UnreadableError> for ReadError {
    fn from(error: UnreadableError) -> Self {
        match error {
            UnreadableError::Missing => Self::Refused(FetchRefusal::Missing),
            UnreadableError::Link => Self::Refused(FetchRefusal::Link),
            UnreadableError::NotRegular => Self::Refused(FetchRefusal::NotRegular),
            UnreadableError::TooLarge => Self::Refused(FetchRefusal::TooLarge),
            UnreadableError::Failed(error) => Self::Failed(error),
        }
    }
}

impl From<UnresolvedError> for ReadError {
    fn from(error: UnresolvedError) -> Self {
        match error {
            UnresolvedError::Missing => Self::Refused(FetchRefusal::Missing),
            UnresolvedError::Refused { reason, target: _ } => Self::Refused(reason),
            UnresolvedError::Failed(error) => Self::Failed(error),
        }
    }
}

pub fn inspect(root: &Path, path: &ConfigFilePath) -> Found {
    let real = match resolve(root, path) {
        Ok(real) => real,
        Err(UnresolvedError::Refused { reason, target }) => return Found::Link { target, reason },
        Err(UnresolvedError::Missing) => return Found::Missing,
        Err(UnresolvedError::Failed(error)) => return unseen(path, &error),
    };

    let link = real.linked.then(|| real.path.clone());

    match look(root, &real.path) {
        Found::File { link: _ } => Found::File { link },
        Found::Folder { files, link: _ } => Found::Folder { files, link },
        Found::Other => link.map_or(Found::Other, |target| Found::Link {
            target: toolbox_text::plain(target.as_str()),
            reason: FetchRefusal::NotRegular,
        }),
        found @ (Found::Link {
            target: _,
            reason: _,
        }
        | Found::Missing
        | Found::Hidden) => found,
    }
}

/// What the real path `path` is, without following a symlink. One that
/// appeared since the path was resolved counts as missing: the next look
/// follows it.
fn look(root: &Path, path: &ConfigFilePath) -> Found {
    let (folder, name) = path.split();
    let dir = match open_folder(root, folder) {
        Ok(dir) => dir,
        Err(ReadError::Refused(_)) => return Found::Missing,
        Err(ReadError::Failed(error)) => return unseen(path, &error),
    };

    let stat = match rustix::fs::statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => stat,
        Err(error) => return unseen(path, &error.into()),
    };

    match FileType::from_raw_mode(stat.st_mode) {
        FileType::RegularFile => Found::File { link: None },
        FileType::Symlink => Found::Missing,
        FileType::Directory => match open_folder(root, path.relative())
            .map_err(|_refused| ())
            .and_then(|opened| secure::regular_files(&opened).map_err(|_unlisted| ()))
        {
            Ok(mut files) => {
                files.truncate(MAX_FOLDER_FILES);
                Found::Folder { files, link: None }
            }
            Err(()) => Found::Hidden,
        },
        FileType::Fifo
        | FileType::Socket
        | FileType::CharacterDevice
        | FileType::BlockDevice
        | FileType::Unknown => Found::Other,
    }
}

/// What a `path` that cannot be looked at counts as.
fn unseen(path: &ConfigFilePath, error: &io::Error) -> Found {
    if error.kind() == io::ErrorKind::PermissionDenied {
        return Found::Hidden;
    }

    if error.kind() != io::ErrorKind::NotFound {
        tracing::warn!("{path} counts as missing: {error}");
    }

    Found::Missing
}

/// # Errors
///
/// [`ReadError::Refused`] for a missing file, a symlink that leads to
/// nothing the toolbox edits, and a file that is not regular, too large or
/// no text. [`ReadError::Failed`] when the system refuses the read.
pub fn read_config_file(root: &Path, path: &ConfigFilePath) -> Result<ConfigRead, ReadError> {
    let real = resolve(root, path)?;
    let content = read_real(root, &real.path)?;

    Ok(ConfigRead {
        path: real.path,
        content,
    })
}

/// No symlink is followed, neither as the file nor as a folder on the way.
///
/// # Errors
///
/// Like [`read_config_file`], and [`FetchRefusal::Link`] for a symlink
/// that stands in the way since the path was resolved.
pub fn read_real(root: &Path, path: &ConfigFilePath) -> Result<ConfigText, ReadError> {
    let (folder, name) = path.split();
    let dir = open_folder(root, folder)?;

    read_text(&dir, name).map(|(text, _)| text)
}

/// A missing folder, or a symlink where one should be, is an answer.
pub fn open_folder(root: &Path, folder: &str) -> Result<OwnedFd, ReadError> {
    secure::open_dir(root, Path::new(folder)).map_err(|error| {
        error
            .raw_os_error()
            .map(rustix::io::Errno::from_raw_os_error)
            .map_or(ReadError::Failed(error), |errno| {
                UnreadableError::from(errno).into()
            })
    })
}

pub fn read_text(dir: &OwnedFd, name: &str) -> Result<(ConfigText, Attributes), ReadError> {
    let file = secure::read_regular(dir, name, MAX_CONFIG_BYTES)?;
    let text = ConfigText::from_bytes(file.content).map_err(|error| {
        ReadError::Refused(match error {
            InvalidConfigTextError::TooLarge { max: _ } => FetchRefusal::TooLarge,
            InvalidConfigTextError::NotText => FetchRefusal::NotText,
        })
    })?;

    Ok((text, file.attributes))
}

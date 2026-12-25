//! The copy and its meta file on disk. Both are only ever replaced whole.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use toolbox_fs::{Mode, Permissions, Replace};
use toolbox_https::Validators;

use crate::{CacheError, Throttled};

/// Only the user reads the copy, as the rest of the cache folder.
const PRIVATE: Permissions = Permissions::Exactly(Mode::RUSR.union(Mode::WUSR));

/// What the last attempt left behind besides the copy.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    #[serde(flatten)]
    pub validators: Validators,
    /// Whole seconds since the epoch.
    #[serde(with = "jiff::fmt::serde::timestamp::second::optional")]
    pub last_attempt: Option<Timestamp>,
    pub failed: bool,
}

pub enum Found<T> {
    Copy(T),
    Nothing,
    Unreadable(serde_json::Error),
}

#[derive(Debug, thiserror::Error)]
#[error("{}: {error}", path.display())]
pub struct UnstoredError {
    path: PathBuf,
    error: io::Error,
}

impl<T> Throttled<T>
where
    T: Serialize + DeserializeOwned,
{
    /// A missing, unreadable or broken meta file is no attempt yet.
    pub(super) fn meta(&self) -> Meta {
        present(&self.meta, std::fs::read(&self.meta))
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub(super) fn copy(&self) -> Result<Found<T>, UnstoredError> {
        let bytes = match std::fs::read(&self.copy) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Found::Nothing),
            Err(error) => return Err(UnstoredError::at(&self.copy, error)),
        };

        Ok(serde_json::from_slice(&bytes).map_or_else(Found::Unreadable, Found::Copy))
    }

    /// Removes the copy with its attempt, so the next read downloads. Only
    /// for the holder of the lock between processes, else the copy may be
    /// the one another process just stored.
    pub(super) fn forget(&self) -> Result<Meta, UnstoredError> {
        std::fs::remove_file(&self.copy).map_err(|error| UnstoredError::at(&self.copy, error))?;

        let meta = Meta::default();
        self.write(&self.meta, &meta)?;
        Ok(meta)
    }

    pub(super) fn write(&self, file: &Path, value: &impl Serialize) -> Result<(), UnstoredError> {
        std::fs::create_dir_all(&self.folder)
            .map_err(|error| UnstoredError::at(&self.folder, error))?;
        let bytes =
            serde_json::to_vec(value).map_err(|error| UnstoredError::at(file, error.into()))?;

        toolbox_fs::replace(file, &bytes, &Replace::new(PRIVATE))
            .map(drop)
            .map_err(|error| UnstoredError::at(file, error))
    }
}

impl UnstoredError {
    fn at(path: &Path, error: io::Error) -> Self {
        Self {
            path: path.to_path_buf(),
            error,
        }
    }
}

impl<E> From<UnstoredError> for CacheError<E> {
    fn from(unstored: UnstoredError) -> Self {
        Self::Storage {
            path: unstored.path,
            error: Arc::new(unstored.error),
        }
    }
}

/// `None` in place of a failure. One other than a missing file is logged.
pub fn present<T>(path: &Path, result: io::Result<T>) -> Option<T> {
    toolbox_fs::absent_as_none(result).unwrap_or_else(|error| {
        tracing::warn!("{} counts as missing: {error}", path.display());
        None
    })
}

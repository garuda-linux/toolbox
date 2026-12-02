//! A downloaded copy in a folder of its own and the rule of how often it
//! is downloaded again. The caller hands in the download itself, so the
//! AUR's dump and the news feeds keep one set of rules.
//!
//! The lock covers the check and the download, so two readers of this
//! process at once never ask twice. Another process asks on its own.

mod attempt;
#[cfg(test)]
mod tests;

use core::marker::PhantomData;
use core::time::Duration;
use std::fmt;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use parking_lot::Mutex;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use toolbox_fs::{Mode, Permissions, Replace};
use toolbox_https::{Clock, Validators};

pub use crate::attempt::moment;
use crate::attempt::{Attempt, due, next_attempt};

/// Only the user reads the copy, as the rest of the cache folder.
const PRIVATE: Permissions = Permissions::Exactly(Mode::RUSR.union(Mode::WUSR));

/// One copy file and one meta file in a folder, the copy downloaded at
/// most once a period.
pub struct Throttled<T> {
    folder: PathBuf,
    copy: PathBuf,
    meta: PathBuf,
    every: Duration,
    clock: Arc<dyn Clock>,
    lock: Mutex<()>,
    copies: PhantomData<fn() -> T>,
}

/// What one download brought.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fetched<T> {
    /// The server has nothing newer than the copy the validators came from.
    NotModified,
    Fresh {
        copy: T,
        validators: Validators,
    },
}

/// The copy a read answers with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept<T> {
    pub copy: T,
    /// The copy is older than it should be: an attempt failed and no later
    /// one stored or confirmed a copy.
    pub stale: bool,
}

/// Why a read has no copy to answer with.
#[derive(Clone, Debug, thiserror::Error)]
pub enum CacheError<E> {
    /// No copy yet, and the last attempt was less than a period ago.
    #[error("no copy yet, and none is downloaded before {}", moment(*next))]
    Waiting {
        /// When the next attempt is allowed.
        next: Timestamp,
    },
    /// No copy yet and the download failed now.
    #[error(transparent)]
    Fetch(E),
    /// The copy, its meta file or their folder could not be read or written.
    #[error("the copy could not be stored at {}: {error}", path.display())]
    Storage {
        path: PathBuf,
        error: Arc<io::Error>,
    },
}

/// What the last attempt left behind besides the copy.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Meta {
    #[serde(flatten)]
    validators: Validators,
    /// Whole seconds since the epoch, as earlier versions wrote it.
    #[serde(with = "jiff::fmt::serde::timestamp::second::optional")]
    last_attempt: Option<Timestamp>,
    failed: bool,
}

enum Refreshed<T, E> {
    Fresh(T),
    /// Not due, or the server had nothing newer.
    Unchanged,
    Failed(E),
}

#[derive(Debug)]
struct Unstored {
    path: PathBuf,
    error: io::Error,
}

impl<T> Throttled<T>
where
    T: Serialize + DeserializeOwned,
{
    /// `copy` and `meta` are file names inside `folder`, which is created
    /// on the first write.
    #[must_use = "the cache does nothing until asked"]
    pub fn new(
        folder: PathBuf,
        copy: &str,
        meta: &str,
        every: Duration,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            copy: folder.join(copy),
            meta: folder.join(meta),
            folder,
            every,
            clock,
            lock: Mutex::new(()),
            copies: PhantomData,
        }
    }

    /// When the copy was last written, `None` without a copy. It shows a
    /// replaced copy without reading it.
    pub fn modified(&self) -> Option<Timestamp> {
        let written = std::fs::metadata(&self.copy)
            .and_then(|meta| meta.modified())
            .ok()?;

        Timestamp::try_from(written).ok()
    }

    /// The copy as it is on disk, for a caller that must never wait on a
    /// download. `None` without a copy or with one this version cannot
    /// read, which stays for the next refresh to replace.
    pub fn on_disk(&self) -> Option<Kept<T>> {
        let bytes = std::fs::read(&self.copy).ok()?;
        let copy = serde_json::from_slice(&bytes).ok()?;

        Some(Kept {
            copy,
            stale: self.meta().failed,
        })
    }

    /// The copy after a refresh when one is due. `fetch` gets the
    /// validators to send and the time of the attempt. It blocks while it
    /// downloads, so call it off the frame.
    ///
    /// # Errors
    ///
    /// [`CacheError`] when there is no copy to answer with, or the meta
    /// file cannot be written.
    pub fn refreshed<E, F>(&self, fetch: F) -> Result<Kept<T>, CacheError<E>>
    where
        E: fmt::Display,
        F: FnOnce(&Validators, Timestamp) -> Result<Fetched<T>, E>,
    {
        let _one = self.lock.lock();
        let mut meta = self.meta();
        let kept = self.copy(&mut meta)?;

        self.refreshed_locked(meta, kept, fetch)
    }

    /// The copy without a refresh, a caller that must answer at once waits
    /// only the first time. Without a copy it is [`Self::refreshed`].
    ///
    /// # Errors
    ///
    /// [`CacheError`] when there is no copy to answer with.
    pub fn stored<E, F>(&self, fetch: F) -> Result<Kept<T>, CacheError<E>>
    where
        E: fmt::Display,
        F: FnOnce(&Validators, Timestamp) -> Result<Fetched<T>, E>,
    {
        let _one = self.lock.lock();
        let mut meta = self.meta();

        self.copy(&mut meta)?
            .map_or_else(|| self.refreshed_locked(meta, None, fetch), Ok)
    }

    fn refreshed_locked<E, F>(
        &self,
        meta: Meta,
        kept: Option<Kept<T>>,
        fetch: F,
    ) -> Result<Kept<T>, CacheError<E>>
    where
        E: fmt::Display,
        F: FnOnce(&Validators, Timestamp) -> Result<Fetched<T>, E>,
    {
        let now = self.clock.now();
        let (refreshed, meta) = self.refresh(meta, now, kept.is_some(), fetch)?;

        match refreshed {
            Refreshed::Fresh(copy) => Ok(Kept { copy, stale: false }),
            Refreshed::Unchanged => kept
                .map(|kept| Kept {
                    copy: kept.copy,
                    stale: meta.failed,
                })
                .ok_or_else(|| CacheError::Waiting {
                    next: meta
                        .last_attempt
                        .map_or(now, |last| next_attempt(last, self.every)),
                }),
            Refreshed::Failed(why) => {
                tracing::warn!("{} was not refreshed: {why}", self.copy.display());
                kept.map(|kept| Kept {
                    copy: kept.copy,
                    stale: true,
                })
                .ok_or(CacheError::Fetch(why))
            }
        }
    }

    /// Downloads when the attempt is due. Validators go along only
    /// `with_copy`, else a "not modified" would leave nothing to show.
    fn refresh<E, F>(
        &self,
        mut meta: Meta,
        now: Timestamp,
        with_copy: bool,
        fetch: F,
    ) -> Result<(Refreshed<T, E>, Meta), Unstored>
    where
        F: FnOnce(&Validators, Timestamp) -> Result<Fetched<T>, E>,
    {
        match due(meta.last_attempt, now, self.every) {
            Attempt::ClockAhead => {
                meta.last_attempt = Some(now);
                self.write(&self.meta, &meta)?;
                return Ok((Refreshed::Unchanged, meta));
            }
            Attempt::NotDue => return Ok((Refreshed::Unchanged, meta)),
            Attempt::Due => {}
        }

        // Failed until a copy is stored, so a copy that cannot be written
        // leaves the flag set.
        meta.last_attempt = Some(now);
        meta.failed = true;
        self.write(&self.meta, &meta)?;

        let sent = if with_copy {
            meta.validators.clone()
        } else {
            Validators::default()
        };

        let refreshed = match fetch(&sent, now) {
            Ok(Fetched::Fresh { copy, validators }) => {
                // The flag stays set when the copy is not stored, so the
                // validators of a copy that is not there are not kept either.
                match self.write(&self.copy, &copy) {
                    Ok(()) => {
                        meta.validators = validators;
                        meta.failed = false;
                    }
                    Err(error) => tracing::warn!("a new copy was not stored: {error}"),
                }

                Refreshed::Fresh(copy)
            }
            Ok(Fetched::NotModified) => {
                meta.failed = false;
                Refreshed::Unchanged
            }
            Err(why) => Refreshed::Failed(why),
        };

        self.write(&self.meta, &meta)?;
        Ok((refreshed, meta))
    }

    /// A missing or broken meta file is no attempt yet. Both files are
    /// only ever replaced whole, so a broken one is rare.
    fn meta(&self) -> Meta {
        std::fs::read(&self.meta)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// A copy this version cannot read, such as one an older version
    /// wrote, is removed with its attempt, so the next read downloads.
    fn copy(&self, meta: &mut Meta) -> Result<Option<Kept<T>>, Unstored> {
        let bytes = match std::fs::read(&self.copy) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(Unstored::at(&self.copy, error)),
        };

        match serde_json::from_slice(&bytes) {
            Ok(copy) => Ok(Some(Kept {
                copy,
                stale: meta.failed,
            })),
            Err(error) => {
                tracing::warn!(
                    "{} is unreadable and is downloaded again: {error}",
                    self.copy.display()
                );
                std::fs::remove_file(&self.copy)
                    .map_err(|removing| Unstored::at(&self.copy, removing))?;
                *meta = Meta::default();
                self.write(&self.meta, meta)?;
                Ok(None)
            }
        }
    }

    fn write(&self, file: &Path, value: &impl Serialize) -> Result<(), Unstored> {
        std::fs::create_dir_all(&self.folder).map_err(|error| Unstored::at(&self.folder, error))?;
        let bytes = serde_json::to_vec(value).map_err(|error| Unstored::at(file, error.into()))?;

        toolbox_fs::replace(file, &bytes, &Replace::new(PRIVATE))
            .map(drop)
            .map_err(|error| Unstored::at(file, error))
    }
}

impl<T> fmt::Debug for Throttled<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Throttled")
            .field("copy", &self.copy)
            .field("meta", &self.meta)
            .field("every", &self.every)
            .field("lock", &self.lock)
            .finish_non_exhaustive()
    }
}

impl Unstored {
    fn at(path: &Path, error: io::Error) -> Self {
        Self {
            path: path.to_path_buf(),
            error,
        }
    }
}

impl fmt::Display for Unstored {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.error)
    }
}

impl<E> From<Unstored> for CacheError<E> {
    fn from(unstored: Unstored) -> Self {
        Self::Storage {
            path: unstored.path,
            error: Arc::new(unstored.error),
        }
    }
}

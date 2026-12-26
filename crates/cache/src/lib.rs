//! A downloaded copy in a folder of its own and the rule of how often it
//! is downloaded again. The caller hands in the download itself, so the
//! AUR's dump and the news feeds keep one set of rules.
//!
//! The locks cover the check and the download, so readers at once never
//! ask twice, neither in this process nor in another one. The later ones
//! wait and answer with the copy the first one fetched.

mod attempt;
mod files;
#[cfg(test)]
mod tests;

use core::marker::PhantomData;
use core::time::Duration;
use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;
use std::{fmt, io};

use jiff::Timestamp;
use parking_lot::Mutex;
use serde::Serialize;
use serde::de::DeserializeOwned;
use toolbox_https::{Clock, Conditional, Validators};

pub use crate::attempt::moment;
use crate::attempt::{Attempt, due, next_attempt};
use crate::files::{Found, Meta, UnstoredError};

/// One copy file and one meta file in a folder, the copy downloaded at
/// most once a period.
pub struct Throttled<T> {
    folder: PathBuf,
    copy: PathBuf,
    meta: PathBuf,
    /// Locked by the process that downloads.
    lock_file: PathBuf,
    every: Duration,
    clock: Arc<dyn Clock>,
    lock: Mutex<()>,
    copies: PhantomData<fn() -> T>,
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

enum Refreshed<T, E> {
    Fresh(T),
    /// Not due, or the server had nothing newer.
    Unchanged,
    Failed(E),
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
            lock_file: folder.join(format!("{copy}.lock")),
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
        let written = std::fs::metadata(&self.copy).and_then(|meta| meta.modified());
        let written = files::present(&self.copy, written)?;

        Timestamp::try_from(written).ok()
    }

    /// The copy as it is on disk, for a caller that must never wait on a
    /// download. `None` without a copy or with one this version cannot
    /// read, which stays for the next refresh to replace.
    pub fn on_disk(&self) -> Option<Kept<T>> {
        let bytes = files::present(&self.copy, std::fs::read(&self.copy))?;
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
    /// [`CacheError`] when there is no copy to answer with.
    pub fn refreshed<E, F>(&self, fetch: F) -> Result<Kept<T>, CacheError<E>>
    where
        E: fmt::Display,
        F: FnOnce(&Validators, Timestamp) -> Result<Conditional<T>, E>,
    {
        let _one = self.lock.lock();
        let download = self.other_processes();
        let meta = self.meta();

        // Reading a large copy takes a while, and readers that download
        // nothing need not take turns.
        let _download = if due(meta.last_attempt, self.clock.now(), self.every) == Attempt::NotDue {
            drop(download);

            if let Found::Copy(copy) = self.copy()? {
                return Ok(Kept {
                    copy,
                    stale: meta.failed,
                });
            }

            self.other_processes()
        } else {
            download
        };

        self.refreshed_locked(fetch)
    }

    /// Waits until no other process downloads the copy. Without the lock
    /// file the download still keeps its rule, so a failure is only logged.
    fn other_processes(&self) -> Option<File> {
        toolbox_fs::locked(&self.lock_file)
            .inspect_err(|error| {
                tracing::warn!("{} was not locked: {error}", self.lock_file.display());
            })
            .ok()
    }

    /// For the holder of the lock between processes. Both files are read
    /// here, as another process may have replaced them during the wait.
    fn refreshed_locked<E, F>(&self, fetch: F) -> Result<Kept<T>, CacheError<E>>
    where
        E: fmt::Display,
        F: FnOnce(&Validators, Timestamp) -> Result<Conditional<T>, E>,
    {
        let mut meta = self.meta();
        let kept = match self.copy()? {
            Found::Copy(copy) => Some(copy),
            Found::Nothing => None,
            Found::Unreadable(error) => {
                tracing::warn!(
                    "{} is unreadable and is downloaded again: {error}",
                    self.copy.display()
                );
                meta = self.forget()?;
                None
            }
        };

        let now = self.clock.now();
        let (refreshed, meta) = match self.refresh(meta, now, kept.is_some(), fetch) {
            Ok(refreshed) => refreshed,
            Err(error) => {
                let Some(copy) = kept else {
                    return Err(error.into());
                };

                tracing::warn!("no newer copy is asked for, the attempt was not stored: {error}");

                return Ok(Kept { copy, stale: true });
            }
        };

        match refreshed {
            Refreshed::Fresh(copy) => Ok(Kept { copy, stale: false }),
            Refreshed::Unchanged => kept
                .map(|copy| Kept {
                    copy,
                    stale: meta.failed,
                })
                .ok_or_else(|| CacheError::Waiting {
                    next: meta
                        .last_attempt
                        .map_or(now, |last| next_attempt(last, self.every)),
                }),
            Refreshed::Failed(why) => {
                tracing::warn!("{} was not refreshed: {why}", self.copy.display());
                kept.map(|copy| Kept { copy, stale: true })
                    .ok_or(CacheError::Fetch(why))
            }
        }
    }

    /// Downloads when the attempt is due. Validators go along only
    /// `with_copy`, else a "not modified" would leave nothing to show.
    ///
    /// # Errors
    ///
    /// When the time of the attempt cannot be stored. Nothing was asked then.
    fn refresh<E, F>(
        &self,
        mut meta: Meta,
        now: Timestamp,
        with_copy: bool,
        fetch: F,
    ) -> Result<(Refreshed<T, E>, Meta), UnstoredError>
    where
        F: FnOnce(&Validators, Timestamp) -> Result<Conditional<T>, E>,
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
            Ok(Conditional::Fresh {
                body: copy,
                validators,
            }) => {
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
            Ok(Conditional::NotModified) => {
                meta.failed = false;
                Refreshed::Unchanged
            }
            Err(why) => Refreshed::Failed(why),
        };

        if let Err(error) = self.write(&self.meta, &meta) {
            tracing::warn!("the outcome of an attempt was not stored: {error}");
        }

        Ok((refreshed, meta))
    }
}

impl<T> fmt::Debug for Throttled<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Throttled")
            .field("copy", &self.copy)
            .field("meta", &self.meta)
            .field("lock_file", &self.lock_file)
            .field("every", &self.every)
            .field("lock", &self.lock)
            .finish_non_exhaustive()
    }
}

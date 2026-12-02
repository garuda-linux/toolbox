//! The local copy of the dump under the once-a-day rule of
//! `toolbox-cache`.

#[cfg(test)]
mod tests;

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use jiff::Timestamp;
use toolbox_cache::{CacheError, Fetched, Kept, Throttled};
use toolbox_https::{Clock, SystemClock, Validators};
use toolbox_state::aur::AurIndex;

use crate::dump::parse;
use crate::https::AurTransport;
use crate::transport::{Answer, Transport};
use crate::{AurError, AurSource, DUMP_URL, DownloadError, REFRESH_EVERY};

const INDEX_FILE: &str = "index.json";
const META_FILE: &str = "meta.json";

/// The dump unpacks to about 80 MB. Far more is no dump of the AUR.
const MAX_UNPACKED_BYTES: u64 = 256 << 20;

/// The trimmed copy in a folder of its own, downloaded at most once a
/// day.
pub struct Cache {
    copy: Throttled<AurIndex>,
    transport: Arc<dyn Transport>,
}

impl Cache {
    #[must_use = "the cache does nothing until asked"]
    pub fn new(folder: PathBuf, transport: Arc<dyn Transport>, clock: Arc<dyn Clock>) -> Self {
        Self {
            copy: Throttled::new(folder, INDEX_FILE, META_FILE, REFRESH_EVERY, clock),
            transport,
        }
    }

    #[must_use = "the cache does nothing until asked"]
    pub fn system(folder: PathBuf) -> Self {
        Self::new(folder, Arc::new(AurTransport::new()), Arc::new(SystemClock))
    }

    /// When the copy was last written, `None` without a copy. It shows a
    /// replaced copy without reading it.
    pub fn modified(&self) -> Option<Timestamp> {
        self.copy.modified()
    }

    /// The copy on disk, never downloaded. `None` without a readable one.
    pub fn on_disk(&self) -> Option<AurIndex> {
        self.copy.on_disk().map(index)
    }

    fn fetch(&self, sent: &Validators, now: Timestamp) -> Result<Fetched<AurIndex>, DownloadError> {
        match self
            .transport
            .get(DUMP_URL, sent)
            .map_err(DownloadError::Request)?
        {
            Answer::Fresh { body, validators } => {
                let packages = parse(body, MAX_UNPACKED_BYTES).map_err(DownloadError::Dump)?;

                Ok(Fetched::Fresh {
                    copy: AurIndex {
                        packages,
                        downloaded: now.as_second(),
                        stale: false,
                    },
                    validators,
                })
            }
            Answer::NotModified => Ok(Fetched::NotModified),
        }
    }
}

impl fmt::Debug for Cache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cache")
            .field("copy", &self.copy)
            .finish_non_exhaustive()
    }
}

impl AurSource for Cache {
    fn index(&self) -> Result<AurIndex, AurError> {
        self.copy
            .refreshed(|sent, now| self.fetch(sent, now))
            .map(index)
            .map_err(AurError::from)
    }

    fn stored(&self) -> Result<AurIndex, AurError> {
        self.copy
            .stored(|sent, now| self.fetch(sent, now))
            .map(index)
            .map_err(AurError::from)
    }
}

impl From<CacheError<DownloadError>> for AurError {
    fn from(failure: CacheError<DownloadError>) -> Self {
        match failure {
            CacheError::Waiting { next } => Self::Waiting { next },
            CacheError::Fetch(why) => Self::Download(why),
            CacheError::Storage { path, error } => Self::Storage { path, error },
        }
    }
}

/// The mark lives in the cache's meta file, never in the copy.
fn index(kept: Kept<AurIndex>) -> AurIndex {
    AurIndex {
        stale: kept.stale,
        ..kept.copy
    }
}

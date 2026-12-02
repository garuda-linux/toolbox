//! The AUR, read from its daily metadata dump only: no RPC call, no URL
//! built from input. [`Cache`] downloads the dump at most once a day with
//! a conditional request, keeps a trimmed copy in the cache folder and
//! answers from it. Every text of the dump is cleaned before it is kept.
//!
//! HTTP sits behind [`Transport`] and time behind [`Clock`], so the rules
//! are tested without a network. [`AurTransport`] is the real transport.

mod cache;
mod clean;
mod dump;
mod https;
mod transport;

use core::time::Duration;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

pub use cache::Cache;
pub use dump::DumpError;
pub use https::AurTransport;
pub use toolbox_https::{ClientError, Clock, RequestError, SystemClock, Validators};
use toolbox_state::aur::AurIndex;
pub use transport::{Answer, Transport};

/// The app asks the AUR for nothing else.
pub(crate) const DUMP_URL: &str = "https://aur.archlinux.org/packages-meta-ext-v1.json.gz";

/// The AUR builds the dump once a day, and a failing client must not retry in a loop.
pub(crate) const REFRESH_EVERY: Duration = Duration::from_hours(24);

pub trait AurSource: Send + Sync {
    /// Blocks while it downloads, so call it off the frame.
    ///
    /// # Errors
    ///
    /// [`AurError`] when there is no copy to answer with.
    fn index(&self) -> Result<AurIndex, AurError>;

    /// A caller that must answer at once waits only the first time.
    ///
    /// # Errors
    ///
    /// [`AurError`] when there is no copy to answer with.
    fn stored(&self) -> Result<AurIndex, AurError> {
        self.index()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DownloadError {
    #[error(transparent)]
    Request(RequestError),
    #[error(transparent)]
    Dump(DumpError),
}

/// Equal when of one kind and read the same, as an I/O error has no
/// equality of its own.
#[derive(Clone, Debug, thiserror::Error)]
pub enum AurError {
    /// No copy yet and the download failed now. Words for the log and a
    /// banner's details.
    #[error("the AUR's package list could not be downloaded: {0}")]
    Download(#[source] DownloadError),
    /// No copy yet, and the last attempt was less than a day ago.
    #[error("the AUR's package list is not downloaded again before {}", toolbox_cache::moment(*next))]
    Waiting {
        /// Seconds since the epoch when the next attempt is allowed.
        next: i64,
    },
    /// The cached copy or the cache folder could not be read or written.
    #[error("the AUR's package list could not be stored at {}: {error}", path.display())]
    Storage {
        path: PathBuf,
        #[source]
        error: Arc<io::Error>,
    },
}

impl PartialEq for AurError {
    fn eq(&self, other: &Self) -> bool {
        core::mem::discriminant(self) == core::mem::discriminant(other)
            && self.to_string() == other.to_string()
    }
}

impl Eq for AurError {}

//! News of Garuda Linux and Arch Linux, read from their RSS feeds only:
//! fixed addresses, nothing built from input. A [`Cache`] per feed
//! downloads it at most every [`REFRESH_EVERY`] with a conditional
//! request and keeps its posts in the cache folder, [`Feeds`] answers with
//! the posts of both, newest first, so Home shows the last posts offline
//! too.
//!
//! HTTP sits behind [`Transport`] and time behind [`Clock`], so the rules
//! are tested without a network. [`NewsTransport`] is the real transport.

mod cache;
mod feed;
mod https;
mod merged;
mod source;

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

pub use cache::Cache;
pub use feed::{FeedError, Post};
pub use https::NewsTransport;
pub use merged::Feeds;
use serde::{Deserialize, Serialize};
pub use source::Source;
pub use toolbox_https::{Clock, RequestError, SystemClock, Validators};

/// How long an attempt, failed or not, holds the next one back.
pub const REFRESH_EVERY: Duration = Duration::from_hours(6);

/// The posts of the last download that worked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct News {
    pub posts: Vec<Post>,
    /// Seconds since the epoch.
    pub downloaded: i64,
    /// The last attempt failed, so newer posts may be missing. Set from
    /// the cache's meta file when the copy is read.
    #[serde(skip)]
    pub stale: bool,
}

/// The server's answer to one GET.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// 304: the copy is current.
    NotModified,
    /// 200 with the feed.
    Fresh {
        body: Vec<u8>,
        validators: Validators,
    },
}

pub trait NewsSource: Send + Sync {
    /// The local copy, downloaded first when the last attempt is older
    /// than [`REFRESH_EVERY`]. Blocks while it downloads, so call it off
    /// the frame.
    ///
    /// # Errors
    ///
    /// [`NewsError`] when there is no copy to answer with.
    fn news(&self) -> Result<News, NewsError>;
}

pub trait Transport: Send + Sync {
    /// # Errors
    ///
    /// [`RequestError`] when the server gave no usable answer. Any status
    /// but 200 and 304 is [`RequestError::Status`], a redirect too.
    fn get(&self, url: &str, validators: &Validators) -> Result<Answer, RequestError>;
}

/// Equal when of one kind and read the same, as an I/O error has no
/// equality of its own.
#[derive(Clone, Debug, thiserror::Error)]
pub enum NewsError {
    /// The download failed now. Returned only without a copy, with one the
    /// cache logs it as a warning and answers with the copy.
    #[error("the forum's news could not be downloaded: {0}")]
    Request(#[source] RequestError),
    /// The download worked, but the feed that came is no valid feed. Like
    /// [`NewsError::Request`], returned only without a copy.
    #[error("the forum's news is no valid feed: {0}")]
    Feed(#[source] FeedError),
    /// No feed is configured at all. With at least one feed, its own
    /// error is returned instead.
    #[error("the forum's news could not be downloaded: no feed")]
    NoFeed,
    /// No copy yet, and the last attempt was too recent to try again.
    #[error("the forum's news is not downloaded again before {}", moment(*next))]
    Waiting {
        /// Seconds since the epoch when the next attempt is allowed.
        next: i64,
    },
    /// The copy, its meta file or the cache folder could not be read or
    /// written.
    #[error("the news copy could not be stored at {}: {error}", path.display())]
    Storage {
        path: PathBuf,
        #[source]
        error: Arc<io::Error>,
    },
}

impl PartialEq for NewsError {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
            && self.to_string() == other.to_string()
    }
}

impl Eq for NewsError {}

/// In UTC, as the CLI shows the wait.
fn moment(seconds: i64) -> String {
    jiff::Timestamp::from_second(seconds).map_or_else(
        |_out_of_range| seconds.to_string(),
        |time| time.strftime("%Y-%m-%d %H:%M").to_string(),
    )
}

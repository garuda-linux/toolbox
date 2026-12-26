//! The local copy of one feed's posts under the six-hour rule of
//! `toolbox-cache`.

#[cfg(test)]
mod tests;

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use jiff::Timestamp;
use toolbox_cache::{CacheError, Throttled};
use toolbox_https::{Conditional, Fetch};

use crate::feed::parse;
use crate::https::feed_https;
use crate::{Clock, News, NewsError, NewsSource, REFRESH_EVERY, Source, SystemClock, Validators};

/// The posts of one feed in files of their own, downloaded at most every
/// [`REFRESH_EVERY`].
pub struct Cache {
    copy: Throttled<News>,
    source: Source,
    server: Arc<dyn Fetch<Vec<u8>>>,
}

impl Cache {
    /// The feed's own files, so one feed's state never touches the other's.
    #[must_use = "the cache does nothing until asked"]
    pub fn new(
        folder: PathBuf,
        source: Source,
        server: Arc<dyn Fetch<Vec<u8>>>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let copy = format!("{}.json", source.key());
        let meta = format!("{}.meta.json", source.key());

        Self {
            copy: Throttled::new(folder, &copy, &meta, REFRESH_EVERY, clock),
            source,
            server,
        }
    }

    #[must_use = "the cache does nothing until asked"]
    pub fn system(folder: PathBuf, source: Source) -> Self {
        Self::new(
            folder,
            source,
            Arc::new(feed_https(source)),
            Arc::new(SystemClock),
        )
    }

    fn fetch(&self, sent: &Validators, now: Timestamp) -> Result<Conditional<News>, NewsError> {
        self.server
            .fetch(self.source.feed(), sent)
            .map_err(|error| NewsError::Request {
                feed: self.source,
                error,
            })?
            .try_map(|body| {
                let posts = parse(&body, self.source).map_err(|error| NewsError::Feed {
                    feed: self.source,
                    error,
                })?;

                Ok(News {
                    posts,
                    downloaded: now,
                    stale: false,
                })
            })
    }
}

impl fmt::Debug for Cache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cache")
            .field("copy", &self.copy)
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

impl NewsSource for Cache {
    fn news(&self) -> Result<News, NewsError> {
        self.copy
            .refreshed(|sent, now| self.fetch(sent, now))
            .map(|kept| News {
                stale: kept.stale,
                ..kept.copy
            })
            .map_err(|failure| match failure {
                CacheError::Waiting { next } => NewsError::Waiting {
                    feed: self.source,
                    next,
                },
                CacheError::Fetch(why) => why,
                CacheError::Storage { path, error } => NewsError::Storage { path, error },
            })
    }
}

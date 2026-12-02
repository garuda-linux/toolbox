//! Every feed as one list, newest first. A feed without a copy leaves the
//! others shown.

#[cfg(test)]
mod tests;

use core::cmp::Reverse;
use core::fmt;
use std::path::Path;
use std::sync::Arc;
use std::thread;

use jiff::Timestamp;
use strum::VariantArray as _;

use crate::{Cache, News, NewsError, NewsSource, Source};

pub struct Feeds {
    feeds: Vec<Arc<dyn NewsSource>>,
}

impl fmt::Debug for Feeds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Feeds").finish_non_exhaustive()
    }
}

impl Feeds {
    #[must_use = "the feeds do nothing until asked"]
    pub fn new(feeds: Vec<Arc<dyn NewsSource>>) -> Self {
        Self { feeds }
    }

    #[must_use = "the feeds do nothing until asked"]
    pub fn system(folder: &Path) -> Self {
        Self::new(
            Source::VARIANTS
                .iter()
                .map(|&source| {
                    let feed: Arc<dyn NewsSource> =
                        Arc::new(Cache::system(folder.to_path_buf(), source));

                    feed
                })
                .collect(),
        )
    }
}

impl NewsSource for Feeds {
    fn news(&self) -> Result<News, NewsError> {
        let mut posts = Vec::new();
        let mut downloaded: Option<Timestamp> = None;
        let mut stale = false;
        let mut failure = None;

        for answer in asked_at_once(&self.feeds) {
            match answer {
                Ok(news) => {
                    posts.extend(news.posts);
                    downloaded = downloaded.max(Some(news.downloaded));
                    stale |= news.stale;
                }
                // The page shows an error only when no feed answers, the log keeps each one.
                Err(error) => {
                    tracing::warn!("a news feed is missing: {error}");
                    failure.get_or_insert(error);
                }
            }
        }

        let Some(downloaded) = downloaded else {
            return Err(failure.unwrap_or_else(|| NewsError::NoFeed));
        };

        // A post without a date sorts last, its place is unknown.
        posts.sort_by_key(|post| Reverse(post.published));

        Ok(News {
            posts,
            downloaded,
            stale,
        })
    }
}

/// Every feed on a thread of its own, so the slowest download sets the
/// wait instead of their sum. The answers come in the order of `feeds`.
fn asked_at_once(feeds: &[Arc<dyn NewsSource>]) -> Vec<Result<News, NewsError>> {
    thread::scope(|scope| {
        #[expect(
            clippy::needless_collect,
            reason = "every thread starts before the first join"
        )]
        let asked: Vec<_> = feeds
            .iter()
            .map(|feed| {
                thread::Builder::new()
                    .name("news-feed".to_owned())
                    .spawn_scoped(scope, || feed.news())
                    // Without a thread the feed is asked on this one.
                    .map_err(|_no_thread| feed)
            })
            .collect();

        asked
            .into_iter()
            .map(|thread| match thread {
                Ok(handle) => handle
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
                Err(feed) => feed.news(),
            })
            .collect()
    })
}

use std::sync::Arc;

use jiff::Timestamp;

use super::Feeds;
use crate::{News, NewsError, NewsSource, Post, Source};

struct Fixed(Result<News, NewsError>);

impl NewsSource for Fixed {
    fn news(&self) -> Result<News, NewsError> {
        self.0.clone()
    }
}

/// Answers only once the other feed has started, so asked one after the
/// other the first one gives up.
struct Waits {
    started: std::sync::mpsc::Sender<()>,
    other: parking_lot::Mutex<std::sync::mpsc::Receiver<()>>,
    posts: Vec<Post>,
}

impl NewsSource for Waits {
    fn news(&self) -> Result<News, NewsError> {
        self.started.send(()).ok();

        self.other
            .lock()
            .recv_timeout(core::time::Duration::from_secs(10))
            .map_err(|_timeout| NewsError::NoFeed)?;

        Ok(News {
            posts: self.posts.clone(),
            downloaded: at(1),
            stale: false,
        })
    }
}

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).unwrap()
}

fn post(title: &str, published: Option<i64>, source: Source) -> Post {
    Post {
        title: toolbox_text::plain(title),
        link: None,
        published: published.map(at),
        source,
        manual: false,
    }
}

fn feed(posts: Vec<Post>, downloaded: i64) -> Arc<dyn NewsSource> {
    Arc::new(Fixed(Ok(News {
        posts,
        downloaded: at(downloaded),
        stale: false,
    })))
}

fn offline() -> Arc<dyn NewsSource> {
    Arc::new(Fixed(Err(NewsError::Request {
        feed: Source::Garuda,
        error: crate::RequestError::NoAnswer(Arc::new(toolbox_https::ClientError::Io(
            std::io::Error::other("no network"),
        ))),
    })))
}

#[test]
fn both_feeds_merge_newest_first() {
    let feeds = Feeds::new(vec![
        feed(
            vec![
                post("Garuda new", Some(300), Source::Garuda),
                post("Garuda old", Some(100), Source::Garuda),
            ],
            10,
        ),
        feed(
            vec![
                post("Arch middle", Some(200), Source::Arch),
                post("Arch undated", None, Source::Arch),
            ],
            20,
        ),
    ]);

    let news = feeds.news().unwrap();
    let titles: Vec<&str> = news.posts.iter().map(|post| post.title.as_str()).collect();

    assert_eq!(
        titles,
        ["Garuda new", "Arch middle", "Garuda old", "Arch undated"]
    );
    assert_eq!(news.downloaded, at(20));
}

#[test]
fn one_feed_offline_leaves_the_other() {
    let feeds = Feeds::new(vec![
        offline(),
        feed(vec![post("Arch", Some(1), Source::Arch)], 5),
    ]);

    assert_eq!(feeds.news().unwrap().posts.len(), 1);
}

#[test]
fn the_list_is_stale_when_one_feed_is() {
    let stale: Arc<dyn NewsSource> = Arc::new(Fixed(Ok(News {
        posts: vec![post("Garuda", Some(2), Source::Garuda)],
        downloaded: at(4),
        stale: true,
    })));

    let fresh = feed(vec![post("Arch", Some(1), Source::Arch)], 5);

    assert!(
        Feeds::new(vec![stale, Arc::clone(&fresh)])
            .news()
            .unwrap()
            .stale
    );
    assert!(!Feeds::new(vec![offline(), fresh]).news().unwrap().stale);
}

#[test]
fn every_feed_offline_says_why() {
    let feeds = Feeds::new(vec![offline(), offline()]);

    assert!(matches!(
        feeds.news(),
        Err(NewsError::Request {
            feed: Source::Garuda,
            error: crate::RequestError::NoAnswer(_)
        })
    ));
}

#[test]
fn the_feeds_download_at_the_same_time() {
    let (garuda_started, garuda_seen) = std::sync::mpsc::channel();
    let (arch_started, arch_seen) = std::sync::mpsc::channel();
    let waits = |started, other, posts| -> Arc<dyn NewsSource> {
        Arc::new(Waits {
            started,
            other: parking_lot::Mutex::new(other),
            posts,
        })
    };

    let feeds = Feeds::new(vec![
        waits(
            garuda_started,
            arch_seen,
            vec![post("Garuda", Some(1), Source::Garuda)],
        ),
        waits(
            arch_started,
            garuda_seen,
            vec![post("Arch", Some(2), Source::Arch)],
        ),
    ]);

    let news = feeds.news().unwrap();
    let titles: Vec<&str> = news.posts.iter().map(|post| post.title.as_str()).collect();

    assert_eq!(titles, ["Arch", "Garuda"]);
}

#[test]
fn the_first_feed_in_order_names_the_failure() {
    let waiting = NewsError::Waiting {
        feed: Source::Arch,
        next: at(7),
    };

    let first = Arc::new(Fixed(Err(waiting)));

    assert!(matches!(
        Feeds::new(vec![first, offline()]).news(),
        Err(NewsError::Waiting {
            feed: Source::Arch,
            next
        }) if next == at(7)
    ));
}

mod conditional;

use core::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use jiff::Timestamp;
use parking_lot::Mutex;
use toolbox_https::{Conditional, Fetch};

use super::{Cache, Clock};
use crate::{NewsError, NewsSource as _, REFRESH_EVERY, RequestError, Source, Validators};

/// The forum's announcements feed, newest post first.
const FEED: &str = include_str!("../feed/fixtures/garuda-announcements.rss");
const NEWEST: &str = "Chaotic-AUR turns 8 years old today! 🎉";
const START: i64 = 1_000_000;

type Answer = Conditional<Vec<u8>>;

struct FakeClock(AtomicI64);

/// Answers from its list, then fails, and keeps what each request sent.
struct FakeTransport {
    answers: Mutex<Vec<Result<Answer, RequestError>>>,
    sent: Mutex<Vec<Validators>>,
}

/// Puts a folder where the copy belongs once the download has been asked
/// for, so the copy cannot be stored after the feed arrived.
struct BlocksCopy {
    copy: std::path::PathBuf,
}

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_second(self.0.load(Ordering::SeqCst)).unwrap()
    }
}

impl FakeTransport {
    fn sent(&self) -> Vec<Validators> {
        self.sent.lock().clone()
    }
}

impl Fetch<Vec<u8>> for FakeTransport {
    fn fetch(&self, _url: &str, validators: &Validators) -> Result<Answer, RequestError> {
        self.sent.lock().push(validators.clone());
        let mut answers = self.answers.lock();
        if answers.is_empty() {
            return Err(no_network());
        }

        answers.remove(0)
    }
}

impl Fetch<Vec<u8>> for BlocksCopy {
    fn fetch(&self, _url: &str, _validators: &Validators) -> Result<Answer, RequestError> {
        std::fs::create_dir_all(&self.copy).unwrap();

        feed()
    }
}

fn hours(count: i64) -> i64 {
    count * 3_600
}

fn setup(
    answers: Vec<Result<Answer, RequestError>>,
) -> (tempfile::TempDir, Arc<FakeClock>, Arc<FakeTransport>, Cache) {
    let folder = tempfile::tempdir().unwrap();
    let clock = Arc::new(FakeClock(AtomicI64::new(START)));
    let transport = Arc::new(FakeTransport {
        answers: Mutex::new(answers),
        sent: Mutex::new(Vec::new()),
    });

    let cache = Cache::new(
        folder.path().join("news"),
        Source::Garuda,
        Arc::<FakeTransport>::clone(&transport),
        Arc::<FakeClock>::clone(&clock),
    );

    (folder, clock, transport, cache)
}

fn tagged(etag: &str) -> Validators {
    Validators {
        etag: Some(etag.to_owned()),
        last_modified: Some("Tue, 01 Oct 2024 00:00:00 GMT".to_owned()),
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "an answer the fake transport hands out"
)]
fn feed() -> Result<Answer, RequestError> {
    Ok(Answer::Fresh {
        body: FEED.as_bytes().to_vec(),
        validators: Validators::default(),
    })
}

fn no_network() -> RequestError {
    RequestError::NoAnswer(Arc::new(toolbox_https::ClientError::Io(
        std::io::Error::other("no network"),
    )))
}

fn offline() -> Result<Answer, RequestError> {
    Err(no_network())
}

#[test]
fn the_first_read_downloads_and_keeps_the_posts() {
    let (_folder, _clock, transport, cache) = setup(vec![feed()]);

    let news = cache.news().unwrap();

    assert_eq!(news.posts.len(), crate::feed::MAX_POSTS);
    assert_eq!(news.posts[0].title, NEWEST);
    assert_eq!(news.downloaded.as_second(), START);
    assert!(!news.stale);
    assert_eq!(transport.sent().len(), 1);
}

#[test]
fn a_second_read_within_six_hours_asks_nobody() {
    let (_folder, clock, transport, cache) = setup(vec![feed()]);
    cache.news().unwrap();

    clock.0.fetch_add(hours(5), Ordering::SeqCst);
    let news = cache.news().unwrap();

    assert_eq!(news.posts.len(), crate::feed::MAX_POSTS);
    assert_eq!(transport.sent().len(), 1);
    assert_eq!(REFRESH_EVERY.as_secs(), 6 * 3_600);
}

#[test]
fn offline_after_six_hours_the_copy_answers_as_stale() {
    let (_folder, clock, transport, cache) = setup(vec![feed(), offline()]);
    cache.news().unwrap();

    clock.0.fetch_add(hours(7), Ordering::SeqCst);
    let news = cache.news().unwrap();

    assert_eq!(news.posts[0].title, NEWEST);
    assert_eq!(news.downloaded.as_second(), START, "the old copy's time");
    assert!(news.stale);
    assert_eq!(transport.sent().len(), 2);
}

#[test]
fn offline_without_a_copy_says_why_then_waits() {
    let (_folder, clock, transport, cache) = setup(vec![offline()]);

    assert!(matches!(
        cache.news(),
        Err(NewsError::Request {
            feed: Source::Garuda,
            error
        }) if error == no_network()
    ));

    clock.0.fetch_add(hours(1), Ordering::SeqCst);
    assert!(matches!(
        cache.news(),
        Err(NewsError::Waiting {
            feed: Source::Garuda,
            next
        }) if next == Timestamp::from_second(START + hours(6)).unwrap()
    ));
    assert_eq!(transport.sent().len(), 1);
}

#[test]
fn a_broken_feed_keeps_the_old_copy_as_stale() {
    let broken = Ok(Answer::Fresh {
        body: b"<rss><channel><item>".to_vec(),
        validators: Validators::default(),
    });

    let (_folder, clock, _transport, cache) = setup(vec![feed(), broken]);
    cache.news().unwrap();

    clock.0.fetch_add(hours(7), Ordering::SeqCst);
    let news = cache.news().unwrap();

    assert_eq!(news.posts[0].title, NEWEST);
    assert!(news.stale);
}

#[test]
fn a_downloaded_feed_that_cannot_be_stored_is_still_shown() {
    let folder = tempfile::tempdir().unwrap();
    let store = folder.path().join("news");
    let clock = Arc::new(FakeClock(AtomicI64::new(START)));
    let transport = Arc::new(BlocksCopy {
        copy: store.join("garuda.json"),
    });

    let cache = Cache::new(store, Source::Garuda, transport, clock);

    assert_eq!(cache.news().unwrap().posts[0].title, NEWEST);
}

#[test]
fn a_storage_error_names_its_file() {
    let (folder, _clock, _transport, cache) = setup(vec![feed()]);
    let meta = folder.path().join("news").join("garuda.meta.json");
    std::fs::create_dir_all(&meta).unwrap();

    assert!(matches!(
        cache.news(),
        Err(NewsError::Storage { path, error: _ }) if path == meta
    ));
}

#[test]
fn a_failure_names_the_feed_it_came_from() {
    let error = NewsError::Request {
        feed: Source::Arch,
        error: no_network(),
    };

    assert!(error.to_string().contains("Arch Linux"), "{error}");
    assert!(!error.to_string().contains("forum"), "{error}");
}

mod attempt;
mod files;
mod processes;
mod stale;
mod stored;

use core::sync::atomic::{AtomicI64, Ordering};
use core::time::Duration;
use std::path::Path;
use std::sync::Arc;

use jiff::Timestamp;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use toolbox_https::{Clock, Conditional, Validators};

use crate::{CacheError, Kept, Throttled};

const PERIOD: i64 = 100;
const START: i64 = 1_700_000_000;
const COPY: &str = "copy.json";
const META: &str = "meta.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Page {
    text: String,
    fetched: i64,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("offline")]
struct OfflineError;

#[derive(Clone)]
enum Scripted {
    Fresh(&'static str, Validators),
    NotModified,
    Fails,
}

/// Answers from its script, then fails, and keeps what each attempt sent.
struct Server {
    script: Mutex<Vec<Scripted>>,
    sent: Mutex<Vec<Validators>>,
    slow: bool,
}

struct FakeClock(AtomicI64);

impl Server {
    fn new(script: impl IntoIterator<Item = Scripted>) -> Arc<Self> {
        Arc::new(Self::with(script, false))
    }

    fn with(script: impl IntoIterator<Item = Scripted>, slow: bool) -> Self {
        let mut script: Vec<Scripted> = script.into_iter().collect();
        script.reverse();

        Self {
            script: Mutex::new(script),
            sent: Mutex::new(Vec::new()),
            slow,
        }
    }

    fn fetch(&self, sent: &Validators, now: Timestamp) -> Result<Conditional<Page>, OfflineError> {
        self.sent.lock().push(sent.clone());
        if self.slow {
            std::thread::sleep(Duration::from_millis(50));
        }

        let next = self.script.lock().pop();
        match next {
            Some(Scripted::Fresh(text, validators)) => Ok(Conditional::Fresh {
                body: page(text, now.as_second()),
                validators,
            }),
            Some(Scripted::NotModified) => Ok(Conditional::NotModified),
            Some(Scripted::Fails) | None => Err(OfflineError),
        }
    }

    fn sent(&self) -> Vec<Validators> {
        self.sent.lock().clone()
    }
}

impl FakeClock {
    fn at(seconds: i64) -> Arc<Self> {
        Arc::new(Self(AtomicI64::new(seconds)))
    }

    fn set(&self, seconds: i64) {
        self.0.store(seconds, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_second(self.0.load(Ordering::SeqCst)).unwrap()
    }
}

fn cache(folder: &Path, clock: &Arc<FakeClock>) -> Throttled<Page> {
    Throttled::new(
        folder.to_path_buf(),
        COPY,
        META,
        Duration::from_secs(PERIOD.unsigned_abs()),
        Arc::<FakeClock>::clone(clock),
    )
}

fn refreshed(
    cache: &Throttled<Page>,
    server: &Server,
) -> Result<Kept<Page>, CacheError<OfflineError>> {
    cache.refreshed(|sent, now| server.fetch(sent, now))
}

fn page(text: &str, fetched: i64) -> Page {
    Page {
        text: text.to_owned(),
        fetched,
    }
}

fn tagged(etag: &str) -> Validators {
    Validators {
        etag: Some(etag.to_owned()),
        last_modified: Some("Tue, 01 Oct 2024 00:00:00 GMT".to_owned()),
    }
}

#[test]
fn the_first_read_fetches_without_validators() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([Scripted::Fresh("one", tagged("\"a\""))]);
    let clock = FakeClock::at(START);

    let kept = refreshed(&cache(folder.path(), &clock), &server).unwrap();

    assert_eq!(
        kept,
        Kept {
            copy: page("one", START),
            stale: false
        }
    );
    assert_eq!(server.sent(), [Validators::default()]);
}

#[test]
fn a_second_read_within_the_period_fetches_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([Scripted::Fresh("one", Validators::default())]);
    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    refreshed(&cache, &server).unwrap();

    clock.set(START + PERIOD - 1);

    assert_eq!(refreshed(&cache, &server).unwrap().copy, page("one", START));
    assert_eq!(server.sent().len(), 1);
}

#[test]
fn the_rule_survives_a_new_cache_on_the_same_folder() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([Scripted::Fresh("one", Validators::default())]);
    let clock = FakeClock::at(START);
    refreshed(&cache(folder.path(), &clock), &server).unwrap();

    refreshed(&cache(folder.path(), &clock), &server).unwrap();

    assert_eq!(server.sent().len(), 1);
}

#[test]
fn a_failure_without_a_copy_is_the_fetch_error_and_waits_a_period() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fails,
        Scripted::Fresh("one", Validators::default()),
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);

    assert!(matches!(
        refreshed(&cache, &server),
        Err(CacheError::Fetch(OfflineError))
    ));

    clock.set(START + PERIOD - 1);
    assert!(matches!(
        refreshed(&cache, &server),
        Err(CacheError::Waiting { next }) if next.as_second() == START + PERIOD
    ));
    assert_eq!(server.sent().len(), 1);

    clock.set(START + PERIOD);
    assert_eq!(refreshed(&cache, &server).unwrap().copy.text, "one");
    assert_eq!(server.sent().len(), 2);
}

#[test]
fn after_the_period_the_stored_validators_are_sent() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fresh("one", tagged("\"a\"")),
        Scripted::Fresh("two", tagged("\"b\"")),
        Scripted::NotModified,
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    refreshed(&cache, &server).unwrap();

    clock.set(START + PERIOD);
    let kept = refreshed(&cache, &server).unwrap();
    clock.set(START + 2 * PERIOD);
    refreshed(&cache, &server).unwrap();

    assert_eq!(kept.copy, page("two", START + PERIOD));
    assert_eq!(
        server.sent(),
        [Validators::default(), tagged("\"a\""), tagged("\"b\"")]
    );
}

#[test]
fn not_modified_keeps_the_copy_and_counts_as_the_attempt() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fresh("one", tagged("\"a\"")),
        Scripted::NotModified,
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    refreshed(&cache, &server).unwrap();

    clock.set(START + PERIOD);
    let kept = refreshed(&cache, &server).unwrap();
    clock.set(START + 2 * PERIOD - 1);
    refreshed(&cache, &server).unwrap();

    assert_eq!(
        kept,
        Kept {
            copy: page("one", START),
            stale: false
        }
    );
    assert_eq!(server.sent().len(), 2);
}

#[test]
fn a_last_attempt_in_the_future_counts_as_now() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fresh("one", Validators::default()),
        Scripted::NotModified,
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    refreshed(&cache, &server).unwrap();

    let back = START - 10 * PERIOD;
    clock.set(back);
    refreshed(&cache, &server).unwrap();
    assert_eq!(
        server.sent().len(),
        1,
        "sent at once after the clock moved back"
    );

    clock.set(back + PERIOD - 1);
    refreshed(&cache, &server).unwrap();
    assert_eq!(
        server.sent().len(),
        1,
        "sent before a period from the present"
    );

    clock.set(back + PERIOD);
    refreshed(&cache, &server).unwrap();
    assert_eq!(server.sent().len(), 2, "waited longer than a period");
}

#[test]
fn without_a_copy_a_future_attempt_waits_a_period_from_now() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([Scripted::Fails]);
    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    refreshed(&cache, &server).unwrap_err();

    let back = START - 10 * PERIOD;
    clock.set(back);

    assert!(matches!(
        refreshed(&cache, &server),
        Err(CacheError::Waiting { next }) if next.as_second() == back + PERIOD
    ));
    assert_eq!(server.sent().len(), 1);
}

#[test]
fn without_a_copy_no_validators_are_sent() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fresh("one", tagged("\"a\"")),
        Scripted::Fresh("two", Validators::default()),
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    refreshed(&cache, &server).unwrap();
    std::fs::remove_file(folder.path().join(COPY)).unwrap();

    clock.set(START + PERIOD);
    refreshed(&cache, &server).unwrap();

    assert_eq!(server.sent().get(1), Some(&Validators::default()));
}

#[test]
fn two_callers_at_once_fetch_once() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::with([Scripted::Fresh("one", Validators::default())], true);
    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);

    std::thread::scope(|scope| {
        let first = scope.spawn(|| refreshed(&cache, &server));
        let second = scope.spawn(|| refreshed(&cache, &server));
        first.join().unwrap().unwrap();
        second.join().unwrap().unwrap();
    });

    assert_eq!(server.sent().len(), 1);
}

/// A server would refuse the condition every time, so the next read
/// downloads the whole copy without it.
#[test]
fn a_stored_validator_no_server_sends_is_not_sent() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fresh("one", tagged("\"a\"")),
        Scripted::Fresh("two", Validators::default()),
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    refreshed(&cache, &server).unwrap();

    // The change: a line break in the stored `ETag`.
    let meta = folder.path().join(META);
    let stored = std::fs::read_to_string(&meta).unwrap();
    std::fs::write(&meta, stored.replace("\\\"a\\\"", "\\\"a\\n\\\"")).unwrap();
    assert_ne!(std::fs::read_to_string(&meta).unwrap(), stored);

    clock.set(START + PERIOD);

    refreshed(&cache, &server).unwrap();

    assert_eq!(server.sent().get(1), Some(&Validators::default()));
}

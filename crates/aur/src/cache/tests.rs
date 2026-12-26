mod files;
mod stale;
mod stored;

use core::sync::atomic::{AtomicI64, Ordering};
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use jiff::Timestamp;
use parking_lot::Mutex;
use toolbox_https::{Clock, Conditional, Fetch, RequestError, Streamed, Validators};

use super::Cache;
use crate::dump::tests::{DUMP, gzipped, unpacked};
use crate::{AurError, AurSource as _, DUMP_URL, DownloadError, DumpError};

const DAY: i64 = 24 * 60 * 60;
const START: i64 = 1_700_000_000;
const ONE_NAMES: [(&str, &str); 5] = [
    ("0ad-boongui", "2.6.11-2"),
    ("0c-ime", "0.2.9-1"),
    ("0xtools", "2.0.3-1"),
    ("10ff-git", "r56.9be5cf0-1"),
    ("10mb.video-git", "r5.940b95e-1"),
];
const TWO_NAMES: [(&str, &str); 4] = [
    ("0ad-boongui", "2.6.11-2"),
    ("0c-ime", "0.3.0-1"),
    ("0xtools", "2.0.3-1"),
    ("10ff-git", "r56.9be5cf0-1"),
];

#[derive(Clone)]
enum Scripted {
    Fresh(Vec<u8>, Validators),
    NotModified,
    Fails,
}

struct Fake {
    script: Mutex<Vec<Scripted>>,
    sent: Mutex<Vec<(String, Validators)>>,
}

struct FakeClock(AtomicI64);

impl Fake {
    fn new(script: impl IntoIterator<Item = Scripted>) -> Arc<Self> {
        let mut script: Vec<Scripted> = script.into_iter().collect();
        script.reverse();
        Arc::new(Self {
            script: Mutex::new(script),
            sent: Mutex::new(Vec::new()),
        })
    }

    fn sent(&self) -> Vec<(String, Validators)> {
        self.sent.lock().clone()
    }
}

impl Fetch<Streamed> for Fake {
    fn fetch(
        &self,
        url: &str,
        validators: &Validators,
    ) -> Result<Conditional<Streamed>, RequestError> {
        self.sent.lock().push((url.to_owned(), validators.clone()));

        let next = self.script.lock().pop();
        match next {
            Some(Scripted::Fresh(dump, answered)) => Ok(Conditional::Fresh {
                body: Box::new(Cursor::new(dump)),
                validators: answered,
            }),
            Some(Scripted::NotModified) => Ok(Conditional::NotModified),
            Some(Scripted::Fails) | None => Err(offline()),
        }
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

fn offline() -> RequestError {
    RequestError::NoAnswer(Arc::new(toolbox_https::ClientError::Io(
        std::io::Error::other("offline"),
    )))
}

fn tagged(etag: &str, date: &str) -> Validators {
    Validators {
        etag: Some(etag.to_owned()),
        last_modified: Some(date.to_owned()),
    }
}

fn cache(folder: &Path, transport: &Arc<Fake>, clock: &Arc<FakeClock>) -> Cache {
    Cache::new(
        folder.to_path_buf(),
        Arc::<Fake>::clone(transport),
        Arc::<FakeClock>::clone(clock),
    )
}

fn one() -> Vec<u8> {
    DUMP.to_vec()
}

/// The dump of a later day, edited from [`DUMP`]: `0c-ime` at a new
/// version and `10mb.video-git` gone.
fn two() -> Vec<u8> {
    let bumped = unpacked().replacen(r#""Version":"0.2.9-1""#, r#""Version":"0.3.0-1""#, 1);
    let mut entries: Vec<serde_json::Value> = serde_json::from_str(&bumped).unwrap();

    entries.pop();
    gzipped(&serde_json::to_string(&entries).unwrap())
}

fn names(index: &toolbox_state::aur::AurIndex) -> Vec<(&str, &str)> {
    index
        .packages
        .iter()
        .map(|package| (package.name.as_str(), package.version.as_str()))
        .collect()
}

#[test]
fn the_first_call_downloads_the_dump_without_validators() {
    let folder = tempfile::tempdir().unwrap();
    let transport = Fake::new([Scripted::Fresh(one(), tagged("\"a\"", "Mon"))]);
    let clock = FakeClock::at(START);

    let index = cache(folder.path(), &transport, &clock).index().unwrap();

    assert_eq!(names(&index), ONE_NAMES);
    assert_eq!(index.downloaded.as_second(), START);
    assert!(!index.stale);
    assert_eq!(
        transport.sent(),
        [(DUMP_URL.to_owned(), Validators::default())]
    );
}

#[test]
fn the_copy_on_disk_keeps_its_dates_as_seconds() {
    let folder = tempfile::tempdir().unwrap();
    let transport = Fake::new([Scripted::Fresh(one(), tagged("\"a\"", "Mon"))]);
    let clock = FakeClock::at(START);

    cache(folder.path(), &transport, &clock).index().unwrap();

    let written = std::fs::read_to_string(folder.path().join("index.json")).unwrap();
    assert!(
        written.contains(&format!("\"downloaded\":{START}")),
        "{written}"
    );
    assert!(
        written.contains("\"first_submitted\":1792590299"),
        "{written}"
    );
    assert!(written.contains("\"out_of_date\":null"), "{written}");
}

#[test]
fn a_failure_also_waits_a_day() {
    let folder = tempfile::tempdir().unwrap();
    let transport = Fake::new([
        Scripted::Fails,
        Scripted::Fresh(one(), Validators::default()),
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &transport, &clock);

    assert!(matches!(
        cache.index(),
        Err(AurError::Download(DownloadError::Request(
            RequestError::NoAnswer(_)
        )))
    ));

    clock.set(START + DAY - 1);
    assert!(matches!(
        cache.index(),
        Err(AurError::Waiting { next }) if next == at(START + DAY)
    ));
    assert_eq!(transport.sent().len(), 1);

    clock.set(START + DAY);
    assert_eq!(names(&cache.index().unwrap()), ONE_NAMES);
    assert_eq!(transport.sent().len(), 2);
}

#[test]
fn after_a_day_the_request_carries_the_stored_validators() {
    let folder = tempfile::tempdir().unwrap();
    let transport = Fake::new([
        Scripted::Fresh(one(), tagged("\"abc\"", "Tue, 01 Oct 2024 00:00:00 GMT")),
        Scripted::Fresh(two(), tagged("\"def\"", "Wed, 02 Oct 2024 00:00:00 GMT")),
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &transport, &clock);
    cache.index().unwrap();

    clock.set(START + DAY);
    let index = cache.index().unwrap();

    assert_eq!(names(&index), TWO_NAMES);
    assert_eq!(index.downloaded.as_second(), START + DAY);
    let sent = transport.sent();
    assert_eq!(
        sent.get(1),
        Some(&(
            DUMP_URL.to_owned(),
            tagged("\"abc\"", "Tue, 01 Oct 2024 00:00:00 GMT")
        ))
    );
}

#[test]
fn not_modified_keeps_the_copy_and_counts_as_the_attempt() {
    let folder = tempfile::tempdir().unwrap();
    let transport = Fake::new([
        Scripted::Fresh(one(), tagged("\"a\"", "Mon")),
        Scripted::NotModified,
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &transport, &clock);
    cache.index().unwrap();

    clock.set(START + DAY);
    let index = cache.index().unwrap();
    clock.set(START + 2 * DAY - 1);
    cache.index().unwrap();

    assert_eq!(names(&index), ONE_NAMES);
    assert_eq!(index.downloaded.as_second(), START);
    assert_eq!(transport.sent().len(), 2);
}

#[test]
fn an_unreadable_dump_is_a_failed_attempt() {
    let folder = tempfile::tempdir().unwrap();

    // The dump cut in half, as a broken download leaves it.
    let cut = DUMP.get(..DUMP.len() / 2).unwrap().to_vec();
    let transport = Fake::new([Scripted::Fresh(cut, Validators::default())]);
    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &transport, &clock);

    assert!(matches!(
        cache.index(),
        Err(AurError::Download(DownloadError::Dump(
            DumpError::Unreadable(_)
        )))
    ));
    assert!(matches!(
        cache.index(),
        Err(AurError::Waiting { next }) if next == at(START + DAY)
    ));
    assert_eq!(transport.sent().len(), 1);
}

#[test]
fn the_wait_names_a_moment_not_epoch_seconds() {
    assert_eq!(
        AurError::Waiting { next: at(86_400) }.to_string(),
        "the AUR's package list is not downloaded again before 1970-01-02 00:00"
    );
}

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).unwrap()
}

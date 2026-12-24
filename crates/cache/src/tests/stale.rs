use std::path::Path;

use toolbox_https::{Conditional, Validators};

use super::{
    COPY, FakeClock, META, OfflineError, PERIOD, START, Scripted, Server, cache, page, refreshed,
    tagged,
};
use crate::Kept;

fn meta(folder: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(folder.join(META)).unwrap()).unwrap()
}

#[test]
fn a_copy_after_a_failed_attempt_is_stale_until_one_works() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fresh("one", Validators::default()),
        Scripted::Fails,
        Scripted::NotModified,
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);

    assert!(!refreshed(&cache, &server).unwrap().stale);

    clock.set(START + PERIOD);
    let failed = refreshed(&cache, &server).unwrap();

    assert_eq!(
        failed,
        Kept {
            copy: page("one", START),
            stale: true
        }
    );
    assert!(cache.on_disk().unwrap().stale, "the mark is kept on disk");

    clock.set(START + 2 * PERIOD);
    assert!(!refreshed(&cache, &server).unwrap().stale);
}

#[test]
fn the_attempt_is_stored_as_failed_before_the_fetch() {
    let folder = tempfile::tempdir().unwrap();
    let clock = FakeClock::at(START);

    let mut before = None;

    let kept = cache(folder.path(), &clock).refreshed(|_sent, now| {
        before = Some(meta(folder.path()));
        Ok::<_, OfflineError>(Conditional::Fresh {
            body: page("one", now.as_second()),
            validators: Validators::default(),
        })
    });

    assert!(!kept.unwrap().stale);
    let before = before.unwrap();
    assert_eq!(before["last_attempt"], START);
    assert_eq!(before["failed"], true);
}

#[test]
fn a_stored_copy_clears_the_failed_flag_and_keeps_its_validators() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([Scripted::Fails, Scripted::Fresh("one", tagged("\"a\""))]);
    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);

    refreshed(&cache, &server).unwrap_err();
    assert_eq!(meta(folder.path())["failed"], true);

    clock.set(START + PERIOD);
    refreshed(&cache, &server).unwrap();

    let stored = meta(folder.path());
    assert_eq!(stored["failed"], false);
    assert_eq!(stored["etag"], "\"a\"");
}

#[test]
fn a_fresh_copy_that_cannot_be_written_still_answers_and_stays_failed() {
    let folder = tempfile::tempdir().unwrap();
    let clock = FakeClock::at(START);

    let kept = cache(folder.path(), &clock).refreshed(|_sent, now| {
        // A folder where the copy belongs makes its write fail.
        std::fs::create_dir_all(folder.path().join(COPY)).unwrap();
        Ok::<_, OfflineError>(Conditional::Fresh {
            body: page("one", now.as_second()),
            validators: tagged("\"a\""),
        })
    });

    assert_eq!(kept.unwrap().copy, page("one", START));
    let stored = meta(folder.path());
    assert_eq!(stored["failed"], true);
    assert_eq!(stored["etag"], serde_json::Value::Null);
}

/// An update may change the copy's format. Counted as broken storage, it
/// would hide the copy until the next period.
#[test]
fn an_unreadable_copy_is_no_copy_and_fetches_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fresh("one", tagged("\"a\"")),
        Scripted::Fresh("two", Validators::default()),
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    refreshed(&cache, &server).unwrap();

    // The copy in the format an older version wrote.
    std::fs::write(folder.path().join(COPY), r#"{"old":true}"#).unwrap();
    clock.set(START + 1);

    assert_eq!(
        refreshed(&cache, &server).unwrap().copy,
        page("two", START + 1)
    );
    assert_eq!(
        server.sent(),
        [Validators::default(), Validators::default()]
    );
}

/// A full disk or a read-only folder. Asking anyway would ask again on
/// every read.
#[test]
fn a_copy_answers_as_stale_when_the_attempt_cannot_be_stored() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fresh("one", Validators::default()),
        Scripted::Fresh("two", Validators::default()),
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    refreshed(&cache, &server).unwrap();
    block_meta(folder.path());
    clock.set(START + PERIOD);

    let kept = refreshed(&cache, &server).unwrap();

    assert_eq!(
        kept,
        Kept {
            copy: page("one", START),
            stale: true
        }
    );
    assert_eq!(server.sent().len(), 1);
}

#[test]
fn a_downloaded_copy_answers_when_the_meta_file_cannot_be_written_after_it() {
    let folder = tempfile::tempdir().unwrap();
    let clock = FakeClock::at(START);

    let kept = cache(folder.path(), &clock).refreshed(|_sent, now| {
        block_meta(folder.path());
        Ok::<_, OfflineError>(Conditional::Fresh {
            body: page("one", now.as_second()),
            validators: Validators::default(),
        })
    });

    assert_eq!(
        kept.unwrap(),
        Kept {
            copy: page("one", START),
            stale: false
        }
    );
}

/// A folder where the meta file belongs makes its write fail.
fn block_meta(folder: &Path) {
    std::fs::remove_file(folder.join(META)).unwrap();
    std::fs::create_dir_all(folder.join(META)).unwrap();
}

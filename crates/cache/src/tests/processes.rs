use std::sync::Barrier;

use toolbox_https::Validators;

use super::{COPY, FakeClock, PERIOD, START, Scripted, Server, cache, page, refreshed};

/// Each cache opens its own lock file, as each process does.
#[test]
fn two_processes_at_once_fetch_once_and_both_get_the_new_copy() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::with(
        [
            Scripted::Fresh("one", Validators::default()),
            Scripted::Fresh("two", Validators::default()),
        ],
        true,
    );

    let clock = FakeClock::at(START);

    for (text, at) in [("one", START), ("two", START + PERIOD)] {
        clock.set(at);
        let read = || refreshed(&cache(folder.path(), &clock), &server).unwrap();

        std::thread::scope(|scope| {
            let first = scope.spawn(read);
            let second = scope.spawn(read);
            for kept in [first.join().unwrap(), second.join().unwrap()] {
                assert_eq!(kept.copy, page(text, at));
                assert!(!kept.stale);
            }
        });
    }

    assert_eq!(server.sent().len(), 2);
}

/// The attempt is not due, so only the unreadable copy leads to a download.
#[test]
fn two_processes_at_an_unreadable_copy_fetch_once_and_both_get_the_new_one() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::with(
        [
            Scripted::Fresh("one", Validators::default()),
            Scripted::Fresh("two", Validators::default()),
        ],
        true,
    );

    let clock = FakeClock::at(START);
    refreshed(&cache(folder.path(), &clock), &server).unwrap();

    // The copy in the format an older version wrote.
    std::fs::write(folder.path().join(COPY), r#"{"old":true}"#).unwrap();
    clock.set(START + 1);

    let start = Barrier::new(2);
    let process = || {
        let cache = cache(folder.path(), &clock);
        start.wait();
        refreshed(&cache, &server).unwrap()
    };

    std::thread::scope(|scope| {
        let first = scope.spawn(process);
        let second = scope.spawn(process);
        for kept in [first.join().unwrap(), second.join().unwrap()] {
            assert_eq!(kept.copy, page("two", START + 1));
            assert!(!kept.stale);
        }
    });

    assert_eq!(server.sent().len(), 2);
}

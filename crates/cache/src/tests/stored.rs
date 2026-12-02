use toolbox_https::Validators;

use super::{FakeClock, OfflineError, PERIOD, START, Scripted, Server, cache, page, refreshed};
use crate::{CacheError, Kept, Throttled};

fn stored(
    cache: &Throttled<super::Page>,
    server: &Server,
) -> Result<Kept<super::Page>, CacheError<OfflineError>> {
    cache.stored(|sent, now| server.fetch(sent, now))
}

#[test]
fn a_copy_answers_without_a_fetch_even_when_one_is_due() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fresh("one", Validators::default()),
        Scripted::Fresh("two", Validators::default()),
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    refreshed(&cache, &server).unwrap();
    clock.set(START + 2 * PERIOD);

    let kept = stored(&cache, &server).unwrap();

    assert_eq!(kept.copy, page("one", START));
    assert_eq!(server.sent().len(), 1);
}

#[test]
fn without_a_copy_it_fetches_one() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([Scripted::Fresh("one", Validators::default())]);
    let clock = FakeClock::at(START);

    let kept = stored(&cache(folder.path(), &clock), &server).unwrap();

    assert_eq!(kept.copy, page("one", START));
    assert_eq!(server.sent().len(), 1);
}

#[test]
fn without_a_copy_it_keeps_the_rule() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([
        Scripted::Fails,
        Scripted::Fresh("one", Validators::default()),
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    stored(&cache, &server).unwrap_err();

    let waiting = stored(&cache, &server);

    assert!(matches!(
        waiting,
        Err(CacheError::Waiting { next }) if next.as_second() == START + PERIOD
    ));
    assert_eq!(server.sent().len(), 1);
}

/// Answers with what is on disk only. A broken copy stays for the next
/// download to replace.
#[test]
fn on_disk_answers_the_copy_and_nothing_without_one() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([Scripted::Fresh("one", Validators::default())]);
    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);

    assert_eq!(cache.on_disk(), None);
    refreshed(&cache, &server).unwrap();

    assert_eq!(cache.on_disk().unwrap().copy, page("one", START));

    std::fs::write(folder.path().join(super::COPY), "{").unwrap();
    assert_eq!(cache.on_disk(), None);
    assert!(folder.path().join(super::COPY).exists());
}

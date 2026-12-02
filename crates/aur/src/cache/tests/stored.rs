use toolbox_https::Validators;

use super::{DAY, FakeClock, ONE_NAMES, START, Scripted, at, cache, names, one, two};
use crate::{AurError, AurSource as _};

#[test]
fn a_copy_answers_without_a_request_even_when_a_day_old() {
    let folder = tempfile::tempdir().unwrap();
    let transport = super::Fake::new([
        Scripted::Fresh(one(), Validators::default()),
        Scripted::Fresh(two(), Validators::default()),
    ]);

    let clock = FakeClock::at(START);
    let aur = cache(folder.path(), &transport, &clock);
    aur.index().unwrap();
    clock.set(START + 2 * DAY);

    let index = aur.stored().unwrap();

    assert_eq!(names(&index), ONE_NAMES);
    assert_eq!(transport.sent().len(), 1);
}

#[test]
fn without_a_copy_it_downloads_one() {
    let folder = tempfile::tempdir().unwrap();
    let transport = super::Fake::new([Scripted::Fresh(one(), Validators::default())]);
    let clock = FakeClock::at(START);

    let index = cache(folder.path(), &transport, &clock).stored().unwrap();

    assert_eq!(names(&index), ONE_NAMES);
    assert_eq!(transport.sent().len(), 1);
}

#[test]
fn without_a_copy_it_keeps_the_once_a_day_rule() {
    let folder = tempfile::tempdir().unwrap();
    let transport = super::Fake::new([
        Scripted::Fails,
        Scripted::Fresh(one(), Validators::default()),
    ]);

    let clock = FakeClock::at(START);
    let aur = cache(folder.path(), &transport, &clock);
    aur.stored().unwrap_err();

    let waiting = aur.stored();

    assert_eq!(
        waiting,
        Err(AurError::Waiting {
            next: at(START + DAY)
        })
    );
    assert_eq!(transport.sent().len(), 1);
}

#[test]
fn the_copy_is_known_by_when_it_was_written() {
    let folder = tempfile::tempdir().unwrap();
    let transport = super::Fake::new([Scripted::Fresh(one(), Validators::default())]);
    let clock = FakeClock::at(START);
    let aur = cache(folder.path(), &transport, &clock);
    assert_eq!(aur.modified(), None);

    aur.index().unwrap();

    assert!(
        aur.modified()
            .is_some_and(|stamp| stamp > jiff::Timestamp::UNIX_EPOCH)
    );
}

#[test]
fn on_disk_answers_the_copy_and_never_downloads() {
    let folder = tempfile::tempdir().unwrap();
    let transport = super::Fake::new([Scripted::Fresh(one(), Validators::default())]);
    let clock = FakeClock::at(START);
    let aur = cache(folder.path(), &transport, &clock);

    assert_eq!(aur.on_disk(), None);
    assert_eq!(transport.sent().len(), 0);

    aur.index().unwrap();

    assert_eq!(names(&aur.on_disk().unwrap()), ONE_NAMES);
    assert_eq!(transport.sent().len(), 1);
}

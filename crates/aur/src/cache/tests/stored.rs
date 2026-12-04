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

/// The copy as an older version wrote it, 0 for each unknown date.
#[test]
fn a_zero_date_from_an_older_copy_reads_as_unknown() {
    let folder = tempfile::tempdir().unwrap();
    let transport = super::Fake::new([Scripted::Fresh(one(), Validators::default())]);
    let clock = FakeClock::at(START);
    let aur = cache(folder.path(), &transport, &clock);
    aur.index().unwrap();

    let path = folder.path().join("index.json");
    let mut copy: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();

    for package in copy["packages"].as_array_mut().unwrap() {
        for date in ["out_of_date", "first_submitted", "last_modified"] {
            package[date] = 0_i64.into();
        }
    }

    std::fs::write(&path, copy.to_string()).unwrap();

    let index = aur.on_disk().unwrap();

    assert!(
        index
            .packages
            .iter()
            .all(|package| package.out_of_date.is_none()
                && package.first_submitted.is_none()
                && package.last_modified.is_none())
    );
}

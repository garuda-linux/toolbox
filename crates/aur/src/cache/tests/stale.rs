use toolbox_https::Validators;

use super::{DAY, Fake, FakeClock, ONE_NAMES, START, Scripted, cache, names, one};
use crate::AurSource as _;

#[test]
fn a_copy_after_a_failed_refresh_is_stale_until_one_works() {
    let folder = tempfile::tempdir().unwrap();
    let transport = Fake::new([
        Scripted::Fresh(one(), Validators::default()),
        Scripted::Fails,
        Scripted::NotModified,
    ]);

    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &transport, &clock);

    assert!(!cache.index().unwrap().stale);

    clock.set(START + DAY);
    let failed = cache.index().unwrap();

    assert!(failed.stale);
    assert_eq!(names(&failed), ONE_NAMES);
    assert!(cache.on_disk().unwrap().stale, "the mark is kept on disk");

    clock.set(START + 2 * DAY);
    assert!(!cache.index().unwrap().stale);
}

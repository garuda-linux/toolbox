use toolbox_https::Validators;

use super::{FakeClock, ONE_NAMES, START, Scripted, cache, names, one};
use crate::AurSource as _;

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

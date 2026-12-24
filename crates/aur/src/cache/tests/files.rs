use toolbox_https::Validators;

use super::{Fake, FakeClock, START, Scripted, cache, one};
use crate::{AurError, AurSource as _};

#[test]
fn a_meta_file_that_cannot_be_written_is_a_storage_error() {
    let folder = tempfile::tempdir().unwrap();
    let meta = folder.path().join("meta.json");
    std::fs::create_dir_all(&meta).unwrap();
    let transport = Fake::new([Scripted::Fresh(one(), Validators::default())]);
    let clock = FakeClock::at(START);

    let refused = cache(folder.path(), &transport, &clock).index();

    assert!(matches!(
        refused,
        Err(AurError::Storage { path, error: _ }) if path == meta
    ));
    assert_eq!(transport.sent(), Vec::new());
}

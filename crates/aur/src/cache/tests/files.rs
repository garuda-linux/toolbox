use toolbox_https::Validators;

use super::{Fake, FakeClock, START, Scripted, cache, one};
use crate::{AurError, AurSource as _};

#[test]
fn the_files_are_private() {
    use std::os::unix::fs::PermissionsExt as _;

    let folder = tempfile::tempdir().unwrap();
    let transport = Fake::new([Scripted::Fresh(one(), Validators::default())]);
    let clock = FakeClock::at(START);
    cache(folder.path(), &transport, &clock).index().unwrap();

    for name in ["index.json", "meta.json"] {
        let mode = std::fs::metadata(folder.path().join(name))
            .unwrap()
            .permissions()
            .mode();

        assert_eq!(mode & 0o777, 0o600, "{name}");
    }
}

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

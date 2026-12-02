use std::os::unix::fs::PermissionsExt as _;

use jiff::Timestamp;
use toolbox_https::Validators;

use super::{COPY, FakeClock, META, START, Scripted, Server, cache, refreshed};
use crate::CacheError;

#[test]
fn the_files_are_private() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([Scripted::Fresh("one", Validators::default())]);
    let clock = FakeClock::at(START);
    refreshed(&cache(folder.path(), &clock), &server).unwrap();

    for name in [COPY, META] {
        let mode = std::fs::metadata(folder.path().join(name))
            .unwrap()
            .permissions()
            .mode();

        assert_eq!(mode & 0o777, 0o600, "{name}");
    }
}

#[test]
fn the_folder_is_made_on_the_first_write() {
    let folder = tempfile::tempdir().unwrap();
    let deeper = folder.path().join("cache").join("copies");
    let server = Server::new([Scripted::Fresh("one", Validators::default())]);
    let clock = FakeClock::at(START);

    refreshed(&cache(&deeper, &clock), &server).unwrap();

    assert!(deeper.join(COPY).is_file());
}

#[test]
fn a_meta_file_that_cannot_be_written_holds_the_fetch_back() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(folder.path().join(META)).unwrap();
    let server = Server::new([Scripted::Fresh("one", Validators::default())]);
    let clock = FakeClock::at(START);

    let refused = refreshed(&cache(folder.path(), &clock), &server);

    assert!(matches!(
        refused,
        Err(CacheError::Storage { path, error: _ }) if path == folder.path().join(META)
    ));
    assert_eq!(server.sent(), Vec::<Validators>::new());
}

#[test]
fn a_copy_that_cannot_be_read_is_a_storage_error() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(folder.path().join(COPY)).unwrap();
    let server = Server::new([Scripted::Fresh("one", Validators::default())]);
    let clock = FakeClock::at(START);

    let refused = refreshed(&cache(folder.path(), &clock), &server);

    assert!(matches!(
        refused,
        Err(CacheError::Storage { path, error: _ }) if path == folder.path().join(COPY)
    ));
    assert_eq!(server.sent(), Vec::<Validators>::new());
}

#[test]
fn the_copy_is_known_by_when_it_was_written() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::new([Scripted::Fresh("one", Validators::default())]);
    let clock = FakeClock::at(START);
    let cache = cache(folder.path(), &clock);
    assert_eq!(cache.modified(), None);

    refreshed(&cache, &server).unwrap();

    assert!(
        cache
            .modified()
            .is_some_and(|stamp| stamp > Timestamp::UNIX_EPOCH)
    );
}

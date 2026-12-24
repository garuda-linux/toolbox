use toolbox_https::Validators;

use super::{FakeClock, START, Scripted, Server, cache, page, refreshed};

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

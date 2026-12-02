use core::sync::atomic::Ordering;

use super::{FEED, NEWEST, START, feed, hours, setup, tagged};
use crate::{Answer, NewsSource as _, Validators};

fn tagged_feed(etag: &str) -> Answer {
    Answer::Fresh {
        body: FEED.as_bytes().to_vec(),
        validators: tagged(etag),
    }
}

#[test]
fn not_modified_keeps_the_copy_and_clears_the_mark() {
    let (_folder, clock, transport, cache) =
        setup(vec![Ok(tagged_feed("\"a\"")), Ok(Answer::NotModified)]);

    cache.news().unwrap();

    clock.0.fetch_add(hours(7), Ordering::SeqCst);
    let news = cache.news().unwrap();

    assert_eq!(news.posts[0].title, NEWEST);
    assert_eq!(
        news.downloaded.as_second(),
        START,
        "the copy the server confirmed"
    );
    assert!(!news.stale);
    assert_eq!(transport.sent().len(), 2);
}

#[test]
fn validators_go_along_only_with_a_copy() {
    let (folder, clock, transport, cache) = setup(vec![
        Ok(tagged_feed("\"a\"")),
        Ok(Answer::NotModified),
        feed(),
    ]);

    cache.news().unwrap();

    clock.0.fetch_add(hours(7), Ordering::SeqCst);
    cache.news().unwrap();

    std::fs::remove_file(folder.path().join("news").join("garuda.json")).unwrap();
    clock.0.fetch_add(hours(7), Ordering::SeqCst);
    cache.news().unwrap();

    assert_eq!(
        transport.sent(),
        [
            Validators::default(),
            tagged("\"a\""),
            Validators::default()
        ]
    );
}

#[test]
fn each_feed_keeps_a_copy_and_a_meta_file_of_its_own() {
    use std::os::unix::fs::PermissionsExt as _;

    let (folder, _clock, _transport, cache) = setup(vec![feed()]);
    cache.news().unwrap();

    for name in ["garuda.json", "garuda.meta.json"] {
        let mode = std::fs::metadata(folder.path().join("news").join(name))
            .unwrap()
            .permissions()
            .mode();

        assert_eq!(mode & 0o777, 0o600, "{name}");
    }
}

/// Before the split the copy and the time of the attempt shared one file.
/// Such a file is no copy, so the feed is downloaded at once.
#[test]
fn a_copy_of_the_single_file_format_is_downloaded_again() {
    let (folder, _clock, transport, cache) = setup(vec![feed()]);
    let store = folder.path().join("news");
    std::fs::create_dir_all(&store).unwrap();
    std::fs::write(
        store.join("garuda.json"),
        format!(r#"{{"last_attempt":{START},"news":{{"posts":[],"downloaded":{START}}}}}"#),
    )
    .unwrap();

    assert_eq!(cache.news().unwrap().posts[0].title, NEWEST);
    assert_eq!(transport.sent().len(), 1);
}

use std::panic::catch_unwind;

use super::{MAX_WEB_URL_BYTES, WebUrl};

#[test]
fn http_and_https_addresses_with_a_host_pass() {
    for link in [
        "https://www.gimp.org/",
        "http://gimp.org",
        "https://example.org:8080/a?b=c&d#e",
        "https://github.com/user@name",
        "https://de.wikipedia.org/wiki/Köln",
        "https://köln.de/",
        "http://192.168.1.1:631",
        "http://[::1]:631/",
        "https://[2606:4700:4700::1111]",
        "https://example.org:65535/a%20b",
        "https://example.org:/",
    ] {
        assert_eq!(WebUrl::new(link).unwrap().as_str(), link);
    }
}

#[test]
fn an_address_that_hides_where_it_leads_is_none() {
    let long = format!("https://example.org/{}", "a".repeat(MAX_WEB_URL_BYTES));

    for link in [
        "",
        "--help",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "www.gimp.org",
        "https://",
        "https:///path",
        "https://?query",
        "https://#part",
        "https://:80/",
        "https://.",
        "https://.example.org/",
        "https://[::1",
        "https://[::1/",
        "https://[]/",
        "https://[example.org]/",
        "https://[::1]a/",
        "https://example.org:80a/",
        "https://example.org:65536/",
        "https://example.org:99999999999999999999/",
        "https://exa%6dple.org/",
        "https://[fe80::1%25eth0]/",
        "https://archlinux.org@example.net/x",
        "https://archlinux.org\\@example.net/x",
        "https://example.net\\.archlinux.org/",
        " https://example.org/",
        "https://example.org/a b",
        "https://example.org/\u{7}",
        "https://example.org/\u{202e}gpj.exe",
        "https://exam\u{200b}ple.org/",
        long.as_str(),
    ] {
        assert!(WebUrl::new(link).is_err(), "{link} passed");
        serde_json::from_value::<WebUrl>(link.into()).unwrap_err();
    }
}

#[test]
fn an_address_of_the_app_is_a_whole_one() {
    let long: &'static str =
        format!("https://example.org/{}", "a".repeat(MAX_WEB_URL_BYTES)).leak();

    for link in [
        "https:///path",
        "https://?x",
        "https://#",
        "https://.example.org",
        "https://a\\b.org",
        "https://a@b.org",
        "https://a%62.org",
        "http://example.org",
        long,
    ] {
        assert!(
            catch_unwind(|| WebUrl::from_static(link)).is_err(),
            "{link} passed"
        );
    }
}

#[test]
fn a_stored_address_comes_back() {
    let link = WebUrl::from_static("https://archlinux.org/news/");
    let stored = serde_json::to_string(&link).unwrap();

    assert_eq!(serde_json::from_str::<WebUrl>(&stored).unwrap(), link);
}

/// The path, query and fragment can hold a key, as those of a paste do.
#[test]
fn debug_shows_the_host_alone() {
    for (link, shown) in [
        ("https://bin.example/?abc#key", "https://bin.example…"),
        ("https://bin.example:80/key", "https://bin.example:80…"),
        ("https://bin.example?key", "https://bin.example…"),
        ("https://bin.example", "https://bin.example"),
    ] {
        assert_eq!(
            format!("{:?}", WebUrl::new(link).unwrap()),
            format!("{shown:?}")
        );
    }
}

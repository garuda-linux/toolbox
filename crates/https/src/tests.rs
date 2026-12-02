mod conditional;
mod served;

use std::io::Read as _;
use std::time::Duration;

use ureq::Body;
use ureq::http::Response;

use crate::{
    Answer, Attempt, Clock as _, Https, RequestError, Rules, SystemClock, due, next_attempt,
};

const CAP: u64 = 16;

const RULES: Rules = Rules {
    host: "127.0.0.1",
    timeout: Duration::from_secs(1),
    max_body_bytes: CAP,
};

fn https() -> Https {
    Https::new(&RULES)
}

fn answer(bytes: usize) -> Answer {
    Answer::new(Response::new(Body::builder().data(vec![b'a'; bytes])), CAP)
}

/// Refused before any connection, so no server has to exist.
fn refusal(result: Result<Answer, RequestError>) -> String {
    match result {
        Err(
            error @ (RequestError::NoAnswer(_)
            | RequestError::OtherHost(_)
            | RequestError::InvalidUrl(_)),
        ) => error.to_string(),
        other => panic!("no refusal: {other:?}"),
    }
}

#[test]
fn a_get_over_plain_http_is_refused() {
    let words = refusal(https().get("http://127.0.0.1/", &[]));

    assert!(words.contains("https only"), "{words}");
}

#[test]
fn a_post_over_plain_http_is_refused() {
    let words = refusal(https().post("http://127.0.0.1/", &[], "{}"));

    assert!(words.contains("https only"), "{words}");
}

#[test]
fn a_get_of_another_host_is_refused() {
    let words = refusal(https().get("https://example.org/", &[]));

    assert!(words.contains("the one host"), "{words}");
}

#[test]
fn a_post_to_another_host_is_refused() {
    let words = refusal(https().post("https://example.org/", &[], "{}"));

    assert!(words.contains("the one host"), "{words}");
}

#[test]
fn a_host_that_only_starts_with_the_pinned_one_is_refused() {
    let words = refusal(https().get("https://127.0.0.1.example.org/", &[]));

    assert!(words.contains("the one host"), "{words}");
}

#[test]
fn a_text_below_the_cap_is_read() {
    let below = usize::try_from(CAP - 1).unwrap();

    assert_eq!(answer(below).text(), Ok("a".repeat(below)));
}

#[test]
fn a_text_over_the_cap_is_unreadable() {
    let over = usize::try_from(CAP + 1).unwrap();

    assert!(matches!(
        answer(over).text(),
        Err(RequestError::Unreadable(_))
    ));
}

#[test]
fn a_reader_stops_at_the_cap() {
    let over = usize::try_from(CAP + 1).unwrap();
    let mut body = Vec::new();

    let read = answer(over).reader().read_to_end(&mut body);

    assert!(read.is_err(), "read {} bytes", body.len());
}

#[test]
fn a_reader_hands_on_a_body_within_the_cap() {
    let mut body = Vec::new();

    answer(3).reader().read_to_end(&mut body).unwrap();

    assert_eq!(body, b"aaa");
}

#[test]
fn a_status_the_server_sent_stays_a_status() {
    assert_eq!(
        crate::from_call(ureq::Error::StatusCode(404)),
        RequestError::Status(404)
    );
}

#[test]
fn the_system_clock_is_past_2024() {
    assert!(SystemClock.now() > 1_704_067_200);
}

#[test]
fn another_host_is_its_own_refusal() {
    assert_eq!(
        https().get("https://example.org/", &[]).map(drop),
        Err(RequestError::OtherHost("https://example.org/".to_owned()))
    );
}

/// The host runs other services on other ports, not the one the code
/// names.
#[test]
fn a_port_other_than_443_is_refused() {
    for url in ["https://127.0.0.1:8443/", "https://127.0.0.1:80/"] {
        assert_eq!(
            https().get(url, &[]).map(drop),
            Err(RequestError::OtherHost(url.to_owned())),
            "{url}"
        );
    }
}

#[test]
fn port_443_said_aloud_is_the_same_server() {
    let refused = https().get("https://127.0.0.1:443/", &[]).map(drop);

    assert!(
        !matches!(refused, Err(RequestError::OtherHost(_))),
        "{refused:?}"
    );
}

#[test]
fn a_stored_attempt_allows_the_next_one_after_the_period() {
    let every = Duration::from_secs(100);

    assert_eq!(due(None, 1_000, every), Attempt::Due);
    assert_eq!(due(Some(1_000), 1_099, every), Attempt::NotDue);
    assert_eq!(due(Some(1_000), 1_100, every), Attempt::Due);
    assert_eq!(next_attempt(1_000, every), 1_100);
}

#[test]
fn an_attempt_stored_in_the_future_counts_as_now() {
    assert_eq!(
        due(Some(2_000), 1_000, Duration::from_secs(100)),
        Attempt::ClockAhead
    );
}

use std::sync::mpsc::Receiver;

use super::served::{URL, listening};
use crate::{Answer, Conditional, RequestError, Validators};

const NOT_MODIFIED: &[u8] = b"HTTP/1.1 304 Not Modified\r\nContent-Length: 0\r\n\r\n";

fn heard(requests: &Receiver<Vec<u8>>) -> String {
    String::from_utf8(requests.try_iter().flatten().collect()).unwrap()
}

fn tagged() -> Validators {
    Validators {
        etag: Some("\"abc\"".to_owned()),
        last_modified: Some("Tue, 01 Oct 2024 00:00:00 GMT".to_owned()),
    }
}

fn fresh(conditional: Result<Conditional<Answer>, RequestError>) -> Validators {
    match conditional {
        Ok(Conditional::Fresh {
            body: _,
            validators,
        }) => validators,
        other => panic!("no fresh answer: {other:?}"),
    }
}

#[test]
fn stored_validators_are_sent_as_conditions() {
    let (https, _, requests) = listening(NOT_MODIFIED);

    https.conditional_get(URL, &tagged()).unwrap();

    let request = heard(&requests).to_ascii_lowercase();
    assert!(request.contains("if-none-match: \"abc\"\r\n"), "{request}");
    assert!(
        request.contains("if-modified-since: tue, 01 oct 2024 00:00:00 gmt\r\n"),
        "{request}"
    );
}

#[test]
fn without_validators_no_condition_is_sent() {
    let (https, _, requests) = listening(NOT_MODIFIED);

    https.conditional_get(URL, &Validators::default()).unwrap();

    let request = heard(&requests).to_ascii_lowercase();
    assert!(!request.contains("if-none-match"), "{request}");
    assert!(!request.contains("if-modified-since"), "{request}");
}

#[test]
fn a_304_is_not_modified() {
    let (https, _, _) = listening(NOT_MODIFIED);

    assert!(matches!(
        https.conditional_get(URL, &tagged()),
        Ok(Conditional::NotModified)
    ));
}

#[test]
fn a_200_hands_on_the_body_and_its_validators() {
    let (https, _, _) = listening(
        b"HTTP/1.1 200 OK\r\nETag: \"def\"\r\nLast-Modified: Wed, 02 Oct 2024 00:00:00 GMT\r\nContent-Length: 3\r\n\r\nabc",
    );

    let Ok(Conditional::Fresh { body, validators }) =
        https.conditional_get(URL, &Validators::default())
    else {
        panic!("no fresh answer");
    };

    assert_eq!(
        validators,
        Validators {
            etag: Some("\"def\"".to_owned()),
            last_modified: Some("Wed, 02 Oct 2024 00:00:00 GMT".to_owned()),
        }
    );
    assert_eq!(body.text(), Ok("abc".to_owned()));
}

#[test]
fn a_validator_too_long_is_not_kept() {
    let answer = format!(
        "HTTP/1.1 200 OK\r\nETag: \"{}\"\r\nContent-Length: 0\r\n\r\n",
        "a".repeat(300)
    );

    let (https, _, _) = listening(answer.leak().as_bytes());

    assert_eq!(
        fresh(https.conditional_get(URL, &Validators::default())),
        Validators::default()
    );
}

#[test]
fn a_validator_beyond_ascii_is_not_kept() {
    let (https, _, _) =
        listening("HTTP/1.1 200 OK\r\nETag: \"ä\"\r\nContent-Length: 0\r\n\r\n".as_bytes());

    assert_eq!(
        fresh(https.conditional_get(URL, &Validators::default())),
        Validators::default()
    );
}

#[test]
fn a_2xx_other_than_200_is_a_status() {
    let (https, _, _) = listening(b"HTTP/1.1 204 No Content\r\n\r\n");

    assert_eq!(
        https.conditional_get(URL, &tagged()).err(),
        Some(RequestError::Status(204))
    );
}

#[test]
fn a_redirect_stays_a_status() {
    let (https, _, _) = listening(
        b"HTTP/1.1 301 Moved Permanently\r\nLocation: https://127.0.0.1/elsewhere\r\nContent-Length: 0\r\n\r\n",
    );

    assert_eq!(
        https.conditional_get(URL, &tagged()).err(),
        Some(RequestError::Status(301))
    );
}

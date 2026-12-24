use core::time::Duration;
use std::io;
use std::os::unix::net::UnixStream;
use std::sync::Arc;

use futures_lite::StreamExt as _;
use zbus::connection::Builder;
use zbus::{Connection, Guid, MatchRule, MessageStream, fdo};

use super::client::{bounded, subscribe};
use super::{CALL_TIMEOUT, CallError};

const LONGER: Duration = Duration::from_secs(15);

fn silent_bus() -> impl Future<Output = Result<(), zbus::Error>> {
    core::future::pending()
}

#[tokio::test(start_paused = true)]
async fn a_longer_timeout_outlasts_the_default_one() {
    let started = tokio::time::Instant::now();

    let answer = bounded(LONGER, silent_bus()).await;

    assert_eq!(answer, Err(CallError::TimedOut { after: LONGER }));
    assert_eq!(started.elapsed(), LONGER);
    assert!(started.elapsed() > CALL_TIMEOUT);
}

#[tokio::test(start_paused = true)]
async fn a_bus_that_answers_in_time_is_not_cut_off() {
    let late = async {
        tokio::time::sleep(CALL_TIMEOUT + Duration::from_secs(1)).await;
        Ok(7_u32)
    };

    assert_eq!(bounded(LONGER, late).await, Ok(7));
}

#[test]
fn a_missing_service_is_unavailable() {
    let error = zbus::Error::FDO(Box::new(fdo::Error::ServiceUnknown(
        "org.freedesktop.Notifications".to_owned(),
    )));

    assert_eq!(CallError::from(error), CallError::Unavailable);
}

#[test]
fn a_missing_bus_is_unavailable() {
    let no_address = zbus::Error::Address("no session bus".to_owned());
    let no_socket = zbus::Error::InputOutput(Arc::new(io::Error::from(io::ErrorKind::NotFound)));

    assert_eq!(CallError::from(no_address), CallError::Unavailable);
    assert_eq!(CallError::from(no_socket), CallError::Unavailable);
}

#[test]
fn a_refused_authorization_is_denied() {
    let error = zbus::Error::FDO(Box::new(fdo::Error::AccessDenied(
        "Interactive authentication required.".to_owned(),
    )));

    assert_eq!(CallError::from(error), CallError::Denied);
}

#[test]
fn other_errors_keep_their_name_and_text() {
    let error = zbus::Error::FDO(Box::new(fdo::Error::Failed("busy".to_owned())));

    assert_eq!(
        CallError::from(error),
        CallError::Failed {
            name: "org.freedesktop.DBus.Error.Failed".to_owned(),
            description: Some("busy".to_owned()),
        }
    );
}

#[test]
fn errors_without_a_name_keep_their_text() {
    let error = zbus::Error::Failure("handshake".to_owned());

    assert_eq!(
        CallError::from(error.clone()),
        CallError::Bus {
            error: error.clone()
        }
    );
    assert_eq!(
        CallError::from(error.clone()).reason(),
        Some(error.to_string())
    );
}

/// The log and the window's fallback read these words.
#[test]
fn a_failure_names_its_cause() {
    let described = CallError::Failed {
        name: "org.freedesktop.DBus.Error.Failed".to_owned(),
        description: Some("busy".to_owned()),
    };

    let bare = CallError::Failed {
        name: "org.freedesktop.DBus.Error.Failed".to_owned(),
        description: None,
    };

    assert_eq!(
        described.to_string(),
        "call failed: org.freedesktop.DBus.Error.Failed: busy"
    );
    assert_eq!(
        described.reason().as_deref(),
        Some("org.freedesktop.DBus.Error.Failed: busy")
    );
    assert_eq!(
        bare.to_string(),
        "call failed: org.freedesktop.DBus.Error.Failed"
    );
    assert_eq!(
        CallError::TimedOut { after: LONGER }.to_string(),
        "call failed: timed out after 15 s"
    );
}

#[test]
fn a_bus_error_equals_itself() {
    let error = CallError::Bus {
        error: zbus::Error::InputOutput(Arc::new(io::Error::other("reset"))),
    };

    assert_eq!(error, error.clone());
    assert_ne!(error, CallError::Unavailable);
}

#[test]
fn an_unexpected_answer_says_what_did_not_fit_and_equals_itself() {
    let decoded = serde_json::from_str::<u32>("\"text\"").unwrap_err();
    let words = decoded.to_string();
    let error = CallError::Unexpected {
        error: Arc::new(decoded),
    };

    assert_eq!(
        error.to_string(),
        format!("call failed: unexpected answer: {words}")
    );
    assert_eq!(error, error.clone());
    assert_ne!(
        error,
        CallError::Failed {
            name: "unexpected properties".to_owned(),
            description: Some(words),
        }
    );
}

/// A machine without NetworkManager answers every read with a missing
/// service, which says nothing about the connection the unit lists share.
#[test]
fn only_a_timeout_or_the_bus_s_own_error_blames_the_connection() {
    let missing = CallError::from(zbus::Error::FDO(Box::new(fdo::Error::ServiceUnknown(
        "org.freedesktop.NetworkManager".to_owned(),
    ))));

    let broken = CallError::from(zbus::Error::InputOutput(Arc::new(io::Error::from(
        io::ErrorKind::BrokenPipe,
    ))));

    assert!(!missing.of_the_connection());
    assert!(!CallError::Denied.of_the_connection());
    assert!(
        !CallError::Failed {
            name: "org.freedesktop.NetworkManager.UnknownDevice".to_owned(),
            description: None,
        }
        .of_the_connection()
    );
    assert!(broken.of_the_connection());
    assert!(
        CallError::TimedOut {
            after: CALL_TIMEOUT
        }
        .of_the_connection()
    );
}

/// A bus that greets its client and then answers nothing more.
async fn greeting_bus() -> (Connection, MessageStream) {
    let (server, client) = UnixStream::pair().unwrap();
    let bus = async {
        let mut calls = Builder::unix_stream(server)
            .server(Guid::generate())
            .p2p()
            .build_message_stream()
            .await
            .unwrap();

        let hello = calls.next().await.unwrap().unwrap();
        Connection::from(&calls)
            .reply(&hello.header(), &":1.1")
            .await
            .unwrap();
        calls
    };

    let (calls, client) = tokio::join!(bus, Builder::unix_stream(client).build());
    (client.unwrap(), calls)
}

#[tokio::test]
async fn a_subscription_the_bus_never_confirms_times_out() {
    let (client, _calls) = greeting_bus().await;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .build()
        .unwrap();

    tokio::time::pause();
    let subscribed = tokio::time::timeout(LONGER, subscribe(&client, rule)).await;

    assert_eq!(
        subscribed.map(Result::err),
        Ok(Some(CallError::TimedOut {
            after: CALL_TIMEOUT
        }))
    );
}

use core::time::Duration;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use super::{MissingFactError, ProbeError, SourceError, Stop, Subject, from_io};

fn json() -> Arc<serde_json::Error> {
    Arc::new(serde_json::from_str::<u8>("x").unwrap_err())
}

#[test]
fn a_missing_fact_names_its_source() {
    assert_eq!(
        ProbeError::Failed(SourceError::Missing(MissingFactError::UserId {
            path: PathBuf::from("/proc/self/status"),
        }))
        .reason(),
        Some("/proc/self/status names no user id".to_owned())
    );
}

#[test]
fn a_failure_reads_its_reason_behind_the_prefix() {
    let timed_out = ProbeError::Failed(SourceError::TimedOut {
        command_line: "sleep 60".to_owned(),
        after: Duration::from_millis(500),
    });

    assert_eq!(
        timed_out.to_string(),
        "probe failed: sleep 60: no answer within 0.5 s, stopped"
    );
    assert_eq!(
        ProbeError::Failed(SourceError::NotAFile {
            path: PathBuf::from("/var/log/pacman.log")
        })
        .reason()
        .as_deref(),
        Some("/var/log/pacman.log is no file")
    );
    assert_eq!(
        ProbeError::Unavailable.to_string(),
        "not available on this system"
    );
    assert_eq!(ProbeError::Unavailable.reason(), None);
}

#[test]
fn a_stop_names_why() {
    let stopped = ProbeError::Failed(SourceError::Stopped {
        command_line: "lsblk".to_owned(),
        why: Stop::TooLarge,
    });

    assert_eq!(
        stopped.reason().as_deref(),
        Some("lsblk: the program printed too much")
    );
}

#[test]
fn a_wrapped_error_in_the_text_is_no_source() {
    let failure = SourceError::Json {
        what: Subject::RouteList,
        error: json(),
    };

    assert!(failure.to_string().contains(&json().to_string()));
    assert!(core::error::Error::source(&failure).is_none());
    assert!(core::error::Error::source(&ProbeError::Failed(failure)).is_none());
}

#[test]
fn failures_are_equal_when_of_one_kind_and_subject() {
    let parse = |what: &str| {
        ProbeError::Failed(SourceError::Json {
            what: Subject::Data(what.to_owned()),
            error: json(),
        })
    };

    assert_eq!(parse("ip"), parse("ip"));
    assert_ne!(parse("ip"), parse("health"));
    assert_ne!(
        ProbeError::Failed(SourceError::Io {
            what: Subject::Data("ip".to_owned()),
            error: Arc::new(io::Error::other(json().to_string())),
        }),
        parse("ip"),
        "the same words of another kind"
    );

    let denied = || from_io("x", io::Error::from(io::ErrorKind::PermissionDenied));
    assert_eq!(denied(), denied());
    assert_eq!(
        from_io("x", io::Error::from(io::ErrorKind::NotFound)),
        ProbeError::Unavailable
    );
}

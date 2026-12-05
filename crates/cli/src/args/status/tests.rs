use core::time::Duration;

use clap::error::ErrorKind;

use super::super::Command;
use super::super::tests::parse;
use super::{Interval, StatusArgs};

fn status(args: &[&str]) -> StatusArgs {
    match parse(args).unwrap().command {
        Some(Command::Status(status)) => status,
        other => panic!("not status: {other:?}"),
    }
}

#[test]
fn a_watch_looks_again_every_minute_unless_told_otherwise() {
    let once = status(&["status"]);
    assert!(!once.watch);

    let watch = status(&["status", "--watch"]);
    assert!(watch.watch);
    assert_eq!(watch.interval.duration(), Duration::from_mins(1));
}

#[test]
fn the_interval_takes_a_duration_with_its_unit() {
    let every = |text: &str| status(&["status", "--watch", "--interval", text]).interval;

    assert_eq!(every("30s").duration(), Duration::from_secs(30));
    assert_eq!(every("5m").duration(), Duration::from_mins(5));
    assert_eq!(every("1h30m").duration(), Duration::from_mins(90));
}

#[test]
fn an_interval_without_a_unit_or_under_a_second_is_refused() {
    for text in ["30", "500ms", "-5m", "soon"] {
        let given = format!("--interval={text}");
        let error = parse(&["status", "--watch", &given]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::ValueValidation, "{text}");
    }
}

/// A longer wait reads as a mistake, and a huge one would overflow the
/// clock of the next look.
#[test]
fn an_interval_over_a_day_is_refused() {
    let every = |text: &str| status(&["status", "--watch", "--interval", text]).interval;
    assert_eq!(every("24h").duration(), Duration::from_hours(24));

    for text in ["24h1s", "2d", "9999999999h"] {
        let given = format!("--interval={text}");
        let error = parse(&["status", "--watch", &given]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::ValueValidation, "{text}");
    }
}

#[test]
fn an_interval_needs_a_watch() {
    let error = parse(&["status", "--interval", "5m"]).unwrap_err();

    assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
}

#[test]
fn a_watch_takes_brief_or_json() {
    let brief = status(&["status", "--watch", "--brief"]);
    let json = status(&["status", "--watch", "--json"]);

    assert!(brief.watch && brief.brief && !brief.read.json);
    assert!(json.watch && json.read.json && !json.brief);
    assert_eq!(Interval::default().duration(), Duration::from_mins(1));
}

/// The JSON object holds every fact, a brief line would be lost in it.
#[test]
fn brief_and_json_are_refused_together() {
    for argv in [
        &["status", "--brief", "--json"][..],
        &["status", "--watch", "--brief", "--json"],
    ] {
        let error = parse(argv).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::ArgumentConflict, "{argv:?}");
        assert_eq!(error.exit_code(), 2_i32, "{argv:?}");
    }
}

#[test]
fn a_refused_interval_reads_as_before_the_error_type() {
    let refused = |text: &str| text.parse::<Interval>().unwrap_err().to_string();

    assert_eq!(
        refused("soon"),
        "\"soon\" is no duration, write it as 30s, 5m or 1h30m"
    );
    assert_eq!(refused("24h1s"), "wait at most 24h between two looks");
    assert_eq!(refused("500ms"), "wait at least 1s between two looks");
}

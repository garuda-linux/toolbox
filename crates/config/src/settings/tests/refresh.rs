use core::time::Duration;
use std::fs;

use toolbox_plan::Toggle;

use super::super::Settings;
use super::load;
use crate::{Minutes, RefreshInterval, Status};

pub(super) fn every(minutes: i64) -> RefreshInterval {
    RefreshInterval::Every(Minutes::new(minutes).unwrap())
}

fn intervals() -> [(RefreshInterval, &'static str, Option<u64>); 8] {
    [
        (RefreshInterval::Off, "off", None),
        (every(5), "5m", Some(300)),
        (every(30), "30m", Some(1_800)),
        (every(45), "45m", Some(2_700)),
        (every(60), "1h", Some(3_600)),
        (every(90), "90m", Some(5_400)),
        (every(360), "6h", Some(21_600)),
        (every(1440), "24h", Some(86_400)),
    ]
}

#[test]
fn minutes_outside_five_to_a_day_do_not_exist() {
    for minutes in [0, 4, 1441] {
        Minutes::new(minutes).unwrap_err();
    }
}

#[test]
fn sections_that_write_different_minutes_differ_while_off() {
    let mut thirty = Status::default();
    thirty.set(every(30));
    thirty.set(RefreshInterval::Off);
    let mut hourly = Status::default();
    hourly.set(RefreshInterval::Off);

    assert_ne!(thirty, hourly);
}

#[test]
fn refresh_intervals_read_from_their_short_names() {
    for (interval, text, _) in intervals() {
        let settings: Settings =
            toml::from_str(&format!("[status]\nrefresh = \"{text}\"\n")).unwrap();

        assert_eq!(settings.status.refresh(), interval, "{text}");
    }
}

#[test]
fn refresh_intervals_write_their_short_names() {
    for (interval, text, _) in intervals().into_iter().skip(1) {
        let mut settings = Settings::default();
        settings.status.set(interval);

        let written = toml::to_string_pretty(&settings).unwrap();

        assert!(written.contains("automatic = true"), "{written}");
        assert!(
            written.contains(&format!("refresh = \"{text}\"")),
            "{written}"
        );
    }
}

#[test]
fn checks_turned_off_keep_their_minutes_in_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut settings = Settings::default();
    settings.status.set(every(30));
    settings.status.set(RefreshInterval::Off);

    settings.save(&path).unwrap();

    let written = fs::read_to_string(&path).unwrap();
    assert!(written.contains("automatic = false"), "{written}");
    assert!(written.contains("refresh = \"30m\""), "{written}");

    let loaded = Settings::load(&path);
    assert!(loaded.problem.is_none(), "{:?}", loaded.problem);
    assert_eq!(loaded.settings.status.refresh(), RefreshInterval::Off);
    assert_eq!(loaded.settings.status.turned(Toggle::On), every(30));
}

#[test]
fn the_flag_reads_beside_the_minutes() {
    let off = load("[status]\nautomatic = false\nrefresh = \"45m\"\n");
    let on = load("[status]\nautomatic = true\nrefresh = \"45m\"\n");

    assert!(off.problem.is_none(), "{:?}", off.problem);
    assert_eq!(off.settings.status.refresh(), RefreshInterval::Off);
    assert_eq!(off.settings.status.minutes().get(), 45);
    assert_eq!(on.settings.status.refresh(), every(45));
}

#[test]
fn an_older_file_without_the_flag_still_reads() {
    let off = load("[status]\nrefresh = \"off\"\n");
    let timed = load("[status]\nrefresh = \"45m\"\n");

    assert!(off.problem.is_none(), "{:?}", off.problem);
    assert_eq!(off.settings.status.refresh(), RefreshInterval::Off);
    assert_eq!(off.settings.status.minutes().get(), 60);
    assert!(timed.problem.is_none(), "{:?}", timed.problem);
    assert_eq!(timed.settings.status.refresh(), every(45));
}

#[test]
fn an_older_off_beside_a_bad_field_stays_off() {
    let loaded = load("[general]\nlog_level = \"loud\"\n[status]\nrefresh = \"off\"\n");

    assert!(loaded.problem.is_some());
    assert_eq!(loaded.settings.status.refresh(), RefreshInterval::Off);
}

#[test]
fn refresh_intervals_give_their_period() {
    for (interval, text, seconds) in intervals() {
        assert_eq!(
            interval.period(),
            seconds.map(Duration::from_secs),
            "{text}"
        );
    }
}

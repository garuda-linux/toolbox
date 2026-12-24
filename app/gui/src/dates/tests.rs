use egui::Context;
use toolbox_core::features::packages::history::LogTime;

use super::{day, pacman_moment};
use crate::i18n;

/// 2026-11-14 12:00 UTC, the same day in every time zone from UTC-11 to UTC+11.
const NOON: jiff::Timestamp = jiff::Timestamp::constant(1_794_657_600, 0);

fn in_language(tag: &str) -> Context {
    let ctx = Context::default();
    i18n::set_language(&ctx, &tag.parse().expect("a language tag"));
    ctx
}

#[test]
fn the_day_takes_the_language_medium_format() {
    assert_eq!(day(&in_language("en-US"), NOON), "Nov 14, 2026");
    assert_eq!(day(&in_language("de-DE"), NOON), "14.11.2026");
}

/// Whole-hour zones show the same minutes, so the test holds in any of them.
#[test]
fn a_moment_takes_the_language_short_format() {
    let english = pacman_moment(&in_language("en-US"), LogTime::Instant(NOON));
    let german = pacman_moment(&in_language("de-DE"), LogTime::Instant(NOON));
    assert!(english.contains(":00"), "{english}");
    assert!(german.contains(":00"), "{german}");
    assert!(!german.contains("PM"), "{german}");
    assert_ne!(english, german);
}

#[test]
fn an_old_pacman_line_without_a_zone_reads_as_local_time() {
    let ctx = in_language("de-DE");
    let noon = jiff::civil::date(2026, 11, 14).at(12, 0, 0, 0);
    let line = pacman_moment(&ctx, LogTime::Local(noon));
    assert!(line.contains("14.11.26"), "{line}");
}

#[test]
fn a_new_language_on_the_same_context_takes_its_own_format() {
    let ctx = in_language("en-US");
    assert_eq!(day(&ctx, NOON), "Nov 14, 2026");

    i18n::set_language(&ctx, &"de-DE".parse().expect("a language tag"));
    assert_eq!(day(&ctx, NOON), "14.11.2026");
}

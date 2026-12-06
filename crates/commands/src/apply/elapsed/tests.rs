use core::time::Duration;

use super::elapsed;

fn millis(ms: u64) -> String {
    elapsed(Duration::from_millis(ms))
}

#[test]
fn under_a_minute_shows_tenths_of_a_second() {
    assert_eq!(millis(0), "0.0s");
    assert_eq!(millis(40), "0.0s");
    assert_eq!(millis(4_200), "4.2s");
    assert_eq!(millis(4_249), "4.2s");
    assert_eq!(millis(4_250), "4.3s");
    assert_eq!(millis(59_940), "59.9s");
}

#[test]
fn a_minute_and_more_shows_whole_seconds() {
    assert_eq!(millis(59_950), "1m");
    assert_eq!(millis(63_000), "1m 3s");
    assert_eq!(millis(63_499), "1m 3s");
    assert_eq!(millis(120_000), "2m");
    assert_eq!(millis(3_599_000), "59m 59s");
}

#[test]
fn an_hour_and_more_shows_whole_minutes() {
    assert_eq!(millis(3_599_600), "1h");
    assert_eq!(millis(3_600_000), "1h");
    assert_eq!(millis(3_900_000), "1h 5m");
    assert_eq!(millis(90_000_000), "25h");
}

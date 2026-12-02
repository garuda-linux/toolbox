use core::time::Duration;

use jiff::Timestamp;

use crate::attempt::{Attempt, due, next_attempt};

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).unwrap()
}

#[test]
fn a_stored_attempt_allows_the_next_one_after_the_period() {
    let every = Duration::from_secs(100);

    assert_eq!(due(None, at(1_000), every), Attempt::Due);
    assert_eq!(due(Some(at(1_000)), at(1_099), every), Attempt::NotDue);
    assert_eq!(due(Some(at(1_000)), at(1_100), every), Attempt::Due);
    assert_eq!(next_attempt(at(1_000), every), at(1_100));
}

#[test]
fn an_attempt_stored_in_the_future_counts_as_now() {
    assert_eq!(
        due(Some(at(2_000)), at(1_000), Duration::from_secs(100)),
        Attempt::ClockAhead
    );
}

#[test]
fn the_next_attempt_stops_at_the_last_time() {
    assert_eq!(
        next_attempt(Timestamp::MAX, Duration::from_secs(100)),
        Timestamp::MAX
    );
}

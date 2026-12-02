//! The refresh rule of a cache: one download a period, with the time of
//! every attempt stored before the request goes out. An attempt that
//! fails, hangs or crashes then still holds the next one back for the
//! whole period, and a caller that cannot store the time does not ask.
//! An attempt stored in the future, from a clock set ahead, counts as now,
//! or every download would wait until that time passed.

use core::time::Duration;

use jiff::Timestamp;

/// What the stored time of the last attempt allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attempt {
    /// The stored time lies after `now`. Store `now` and do not ask.
    ClockAhead,
    /// The period has not passed since the stored time.
    NotDue,
    /// No attempt is stored or the period has passed. Store `now`, then ask.
    Due,
}

/// `last` is the stored time of the last attempt, `None` when there was
/// none.
pub fn due(last: Option<Timestamp>, now: Timestamp, every: Duration) -> Attempt {
    match last {
        Some(last) if last > now => Attempt::ClockAhead,
        Some(last) if now < next_attempt(last, every) => Attempt::NotDue,
        _ => Attempt::Due,
    }
}

/// The first time an attempt is due again after the one stored as `last`.
pub fn next_attempt(last: Timestamp, every: Duration) -> Timestamp {
    // Only a calendar unit makes the sum fail, and a `Duration` has none.
    last.saturating_add(every).unwrap_or(Timestamp::MAX)
}

/// `time` as a date and a time in UTC, for a message.
pub fn moment(time: Timestamp) -> String {
    time.strftime("%Y-%m-%d %H:%M").to_string()
}

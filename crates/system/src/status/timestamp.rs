//! Timestamps of `/var/log/pacman.log`.
//!
//! pacman 5.1 and later write `2026-10-09T14:03:11+0200` (local time with
//! its offset). Older logs hold `2024-01-02 10:11`: local time to the
//! minute, without a zone.

#[cfg(test)]
mod tests;

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;

const OLD_FORMAT: &str = "%Y-%m-%d %H:%M";

/// The moment `text` names, `None` when it is no timestamp of either
/// format. RFC 3339 offsets (`+02:00`, `Z`) are read too.
///
/// The old format has no zone. It is read as UTC: without a time zone
/// database the local offset is unknown.
pub(super) fn parse_timestamp(text: &str) -> Option<Timestamp> {
    text.parse().ok().or_else(|| {
        let moment = DateTime::strptime(OLD_FORMAT, text).ok()?;

        TimeZone::UTC.to_timestamp(moment).ok()
    })
}

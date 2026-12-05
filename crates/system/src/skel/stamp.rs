#[cfg(test)]
mod tests;

use jiff::{Timestamp, ZonedDateTime};

/// `now` on its own clock as `YYYYMMDD-HHMMSS`, so the name matches the
/// time the user saw. A time before 1970 counts as the epoch.
pub(super) fn backup_stamp(now: &ZonedDateTime) -> String {
    let local = if now.timestamp() < Timestamp::UNIX_EPOCH {
        Timestamp::UNIX_EPOCH.to_zoned_datetime(now.time_zone().clone())
    } else {
        now.clone()
    };

    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        local.year(),
        local.month(),
        local.day(),
        local.hour(),
        local.minute(),
        local.second()
    )
}

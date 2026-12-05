use jiff::tz::{self, TimeZone};
use jiff::{Timestamp, ZonedDateTime};

use super::backup_stamp;

fn at(seconds: i64) -> ZonedDateTime {
    Timestamp::from_second(seconds)
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC)
}

#[test]
fn the_epoch() {
    assert_eq!(backup_stamp(&at(0)), "19700101-000000");
}

#[test]
fn a_leap_day() {
    assert_eq!(backup_stamp(&at(951_782_400)), "20000229-000000");
    assert_eq!(backup_stamp(&at(1_709_251_199)), "20240229-235959");
}

#[test]
fn the_end_of_a_year() {
    assert_eq!(backup_stamp(&at(946_684_799)), "19991231-235959");
}

#[test]
fn a_century_without_leap_day() {
    assert_eq!(backup_stamp(&at(4_107_542_400)), "21000301-000000");
}

#[test]
fn an_ordinary_moment() {
    assert_eq!(backup_stamp(&at(1_791_551_107)), "20261009-130507");
}

/// 18:03:10 UTC is 19:03:10 in Central European Time, the clock the user
/// reads.
#[test]
fn the_stamp_is_the_local_time() {
    let cet = Timestamp::from_second(1_796_493_790)
        .unwrap()
        .to_zoned_datetime(TimeZone::fixed(tz::offset(1)));

    assert_eq!(backup_stamp(&cet), "20261205-190310");
}

#[test]
fn ignores_fractions_of_a_second() {
    let moment = Timestamp::from_millisecond(1_791_551_107_999)
        .unwrap()
        .to_zoned_datetime(TimeZone::UTC);

    assert_eq!(backup_stamp(&moment), "20261009-130507");
}

#[test]
fn a_time_before_the_epoch_counts_as_the_epoch() {
    assert_eq!(backup_stamp(&at(-5)), "19700101-000000");
}

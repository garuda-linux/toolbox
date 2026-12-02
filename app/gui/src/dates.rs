//! Dates and times as the language writes them, in the system's time zone.
//! ICU lays out the fields, jiff gives the local wall time.

#[cfg(test)]
mod tests;

use std::any::TypeId;
use std::sync::Arc;

use egui::{Context, Id};
use fluent_templates::LanguageIdentifier;
use icu_calendar::Iso;
use icu_datetime::fieldsets::{YMD, YMDT};
use icu_datetime::input::{Date, DateTime, Time};
use icu_datetime::options::TimePrecision;
use icu_datetime::{DateTimeFormatter, DateTimeFormatterPreferences};
use icu_locale_core::Locale;
use jiff::tz::TimeZone;
use jiff::{Timestamp, civil};

use crate::i18n;

/// A formatter and the language it was built for.
struct Built<T> {
    language: LanguageIdentifier,
    formatter: T,
}

/// The day `seconds` after the epoch falls on, in the system's time zone,
/// in the language's medium date format.
pub fn day(ctx: &Context, seconds: i64) -> String {
    let Some(local) = local(seconds) else {
        return String::new();
    };

    let day = local.date();
    let formatted = iso_date(day).and_then(|date| {
        let built = cached(ctx, |preferences| {
            DateTimeFormatter::try_new(preferences, YMD::medium()).ok()
        })?;

        Some(built.formatter.format(&date).to_string())
    });

    formatted.unwrap_or_else(|| day.to_string())
}

/// A moment written as pacman's log writes it, such as
/// `2026-10-09T14:03:11+0200` or `2024-01-02 10:11`, as the language's
/// date and short time in the system's time zone. `None` for any other
/// text.
pub fn pacman_moment(ctx: &Context, text: &str) -> Option<String> {
    let zoned = if text.contains('T') {
        text.parse::<Timestamp>()
            .ok()?
            .to_zoned_datetime(TimeZone::system())
    } else {
        text.parse::<civil::DateTime>()
            .ok()?
            .to_zoned_datetime(TimeZone::system())
            .ok()?
    };

    moment_of(ctx, &zoned.datetime())
}

/// The local date and time of `seconds` after the epoch, in the language's
/// short date and time, to the minute.
pub fn moment(ctx: &Context, seconds: i64) -> Option<String> {
    let local = local(seconds)?;
    moment_of(ctx, &local.datetime())
}

fn iso_date(day: civil::Date) -> Option<Date<Iso>> {
    Date::try_new_iso(
        i32::from(day.year()),
        day.month().unsigned_abs(),
        day.day().unsigned_abs(),
    )
    .ok()
}

fn moment_of(ctx: &Context, time: &civil::DateTime) -> Option<String> {
    let date = iso_date(time.date())?;
    let clock = Time::try_new(
        time.hour().unsigned_abs(),
        time.minute().unsigned_abs(),
        time.second().unsigned_abs(),
        0,
    )
    .ok()?;

    let built = cached(ctx, |preferences| {
        let fields = YMDT::short().with_time_precision(TimePrecision::Minute);
        DateTimeFormatter::try_new(preferences, fields).ok()
    })?;

    let moment = DateTime { date, time: clock };
    Some(built.formatter.format(&moment).to_string())
}

/// The formatter of type `T` for the current language, built once per
/// language, as building one loads its data and a list draws many dates
/// each frame.
fn cached<T>(
    ctx: &Context,
    make: impl FnOnce(DateTimeFormatterPreferences) -> Option<T>,
) -> Option<Arc<Built<T>>>
where
    T: Send + Sync + 'static,
{
    let language = i18n::language(ctx);
    let id = Id::unique(TypeId::of::<Built<T>>());

    let kept = ctx.data(|data| data.get_temp::<Arc<Built<T>>>(id));
    if let Some(built) = kept.filter(|built| built.language == language) {
        return Some(built);
    }

    let formatter = make(preferences(&language))?;
    let built = Arc::new(Built {
        language,
        formatter,
    });

    ctx.data_mut(|data| data.insert_temp(id, Arc::clone(&built)));
    Some(built)
}

fn local(seconds: i64) -> Option<jiff::ZonedDateTime> {
    Some(
        Timestamp::from_second(seconds)
            .ok()?
            .to_zoned_datetime(TimeZone::system()),
    )
}

fn preferences(language: &LanguageIdentifier) -> DateTimeFormatterPreferences {
    Locale::try_from_str(&language.to_string()).map_or_else(
        |_| DateTimeFormatterPreferences::default(),
        DateTimeFormatterPreferences::from,
    )
}

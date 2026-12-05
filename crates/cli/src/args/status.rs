//! `status`: the facts once, or again whenever they change.

#[cfg(test)]
mod tests;

use core::str::FromStr;
use core::time::Duration;

use clap::Args;
use jiff::SignedDuration;

use super::Read;

/// The shortest wait between two looks: each one runs pacman and paru.
const SHORTEST: Duration = Duration::from_secs(1);

/// A longer wait reads as a typo, and the time of the next look stays far
/// from the end of the clock.
const LONGEST: Duration = Duration::from_hours(24);

/// `status`: the facts, or one line for a login message.
#[derive(Clone, Copy, Debug, Default, Args)]
pub struct StatusArgs {
    /// One line, such as "2 updates, restart needed" or "all good". Not
    /// with `--json`, whose object holds every fact.
    #[arg(long, conflicts_with = "json")]
    pub brief: bool,

    /// Look again and again, and print the facts each time they changed,
    /// under the time. Ctrl+C ends it.
    #[arg(long)]
    pub watch: bool,

    /// How long to wait between two looks, such as 30s, 5m or 1h30m.
    #[arg(
        long,
        value_name = "DURATION",
        default_value = "60s",
        requires = "watch"
    )]
    pub interval: Interval,

    #[command(flatten)]
    pub read: Read,
}

/// The wait between two looks of `status --watch`, a second to a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval(Duration);

impl Interval {
    pub const fn duration(self) -> Duration {
        self.0
    }
}

impl Default for Interval {
    fn default() -> Self {
        Self(Duration::from_mins(1))
    }
}

/// A clap value parser, whose error clap prints as the usage error.
impl FromStr for Interval {
    type Err = IntervalError;

    fn from_str(text: &str) -> Result<Self, IntervalError> {
        let parsed: SignedDuration = text
            .parse()
            .map_err(|_unreadable| IntervalError::NoDuration(text.to_owned()))?;

        match Duration::try_from(parsed) {
            Ok(wait) if wait > LONGEST => Err(IntervalError::TooLong),
            Ok(wait) if wait >= SHORTEST => Ok(Self(wait)),
            Ok(_) | Err(_) => Err(IntervalError::TooShort),
        }
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum IntervalError {
    #[error("{0:?} is no duration, write it as 30s, 5m or 1h30m")]
    NoDuration(String),
    #[error("wait at most 24h between two looks")]
    TooLong,
    #[error("wait at least 1s between two looks")]
    TooShort,
}

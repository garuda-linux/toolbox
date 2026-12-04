//! How often the system status is checked again: minutes written as
//! `"45m"`, whole hours as `"3h"`, so the files older versions wrote (`30m`,
//! `1h`, `3h`, `6h`) read and write unchanged.
//!
//! The `[status]` section keeps the on and off flag beside the minutes, so
//! turning the checks off and on again keeps a custom period. Files of
//! older versions had no flag and wrote `refresh = "off"` instead, which
//! still reads as off at the usual hour.

use core::str::FromStr;
use core::time::Duration;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use toolbox_plan::{Bounded, Toggle};

/// The shortest period, so a check never runs back to back.
pub const MIN_MINUTES: u32 = 5;
pub const MAX_MINUTES: u32 = 24 * PER_HOUR;

const PER_HOUR: u32 = 60;

pub type Minutes = Bounded<MIN_MINUTES, MAX_MINUTES>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshInterval {
    /// Only when the user asks.
    Off,
    Every(Minutes),
}

/// A text that is no [`RefreshInterval`], with the words of the file.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "\"{0}\" is no refresh interval: \"off\", or {MIN_MINUTES} to {MAX_MINUTES} minutes such as \"45m\" or \"3h\""
)]
pub struct RefreshIntervalError(String);

/// The `[status]` section of the settings file. The minutes stay while
/// the checks are off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StatusFile", into = "StatusFile")]
pub struct Status {
    on: Toggle,
    minutes: Minutes,
}

/// The section as written: the flag first, then the minutes.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StatusFile {
    /// `None` in a file of an older version, which had no flag.
    #[serde(with = "toolbox_plan::option_as_bool")]
    automatic: Option<Toggle>,
    refresh: RefreshInterval,
}

impl Default for RefreshInterval {
    fn default() -> Self {
        Self::Every(default_minutes())
    }
}

impl Default for Status {
    fn default() -> Self {
        Self {
            on: Toggle::On,
            minutes: default_minutes(),
        }
    }
}

impl Status {
    pub const fn refresh(self) -> RefreshInterval {
        match self.on {
            Toggle::On => RefreshInterval::Every(self.minutes),
            Toggle::Off => RefreshInterval::Off,
        }
    }

    pub const fn minutes(self) -> Minutes {
        self.minutes
    }

    pub const fn set(&mut self, refresh: RefreshInterval) {
        match refresh {
            RefreshInterval::Off => self.on = Toggle::Off,
            RefreshInterval::Every(minutes) => {
                self.on = Toggle::On;
                self.minutes = minutes;
            }
        }
    }

    pub const fn turned(self, on: Toggle) -> RefreshInterval {
        Self { on, ..self }.refresh()
    }
}

impl From<StatusFile> for Status {
    fn from(file: StatusFile) -> Self {
        let minutes = match file.refresh {
            RefreshInterval::Every(minutes) => minutes,
            RefreshInterval::Off => default_minutes(),
        };

        let on = file.automatic.is_none_or(Toggle::is_on) && file.refresh != RefreshInterval::Off;

        Self {
            on: Toggle::from_on(on),
            minutes,
        }
    }
}

impl From<Status> for StatusFile {
    fn from(status: Status) -> Self {
        Self {
            automatic: Some(status.on),
            refresh: RefreshInterval::Every(status.minutes),
        }
    }
}

impl RefreshInterval {
    /// The time between two checks, `None` when only the user starts one.
    pub fn period(self) -> Option<Duration> {
        match self {
            Self::Off => None,
            Self::Every(minutes) => Some(Duration::from_mins(minutes.get().into())),
        }
    }

    fn parsed(text: &str) -> Option<Self> {
        if text == "off" {
            return Some(Self::Off);
        }

        let (number, factor) = if let Some(hours) = text.strip_suffix('h') {
            (hours, PER_HOUR)
        } else {
            (text.strip_suffix('m')?, 1)
        };

        let minutes = number.parse::<u32>().ok()?.checked_mul(factor)?;
        Minutes::new(minutes.into()).ok().map(Self::Every)
    }
}

impl FromStr for RefreshInterval {
    type Err = RefreshIntervalError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parsed(text).ok_or_else(|| RefreshIntervalError(text.to_owned()))
    }
}

impl fmt::Display for RefreshInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Off => f.write_str("off"),
            Self::Every(minutes) if minutes.get() % PER_HOUR == 0 => {
                write!(f, "{}h", minutes.get() / PER_HOUR)
            }
            Self::Every(minutes) => write!(f, "{minutes}m"),
        }
    }
}

impl Serialize for RefreshInterval {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for RefreshInterval {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        String::deserialize(deserializer)?
            .parse()
            .map_err(de::Error::custom)
    }
}

fn default_minutes() -> Minutes {
    Minutes::nearest(PER_HOUR.into())
}

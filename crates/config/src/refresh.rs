//! How often the system status is checked again: minutes written as
//! `"45m"`, whole hours as `"3h"`.
//!
//! The `[status]` section keeps the on and off flag beside the minutes, so
//! turning the checks off and on again keeps a custom period.

use core::time::Duration;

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

/// The `[status]` section of the settings file. The minutes stay while
/// the checks are off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    #[serde(rename = "automatic", with = "toolbox_plan::as_bool")]
    on: Toggle,
    #[serde(
        rename = "refresh",
        serialize_with = "write",
        deserialize_with = "read"
    )]
    minutes: Minutes,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            on: Toggle::On,
            minutes: Minutes::nearest(PER_HOUR.into()),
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

impl RefreshInterval {
    /// The time between two checks, `None` when only the user starts one.
    pub fn period(self) -> Option<Duration> {
        match self {
            Self::Off => None,
            Self::Every(minutes) => Some(Duration::from_mins(minutes.get().into())),
        }
    }
}

fn parsed(text: &str) -> Option<Minutes> {
    let (number, factor) = if let Some(hours) = text.strip_suffix('h') {
        (hours, PER_HOUR)
    } else {
        (text.strip_suffix('m')?, 1)
    };

    let minutes = number.parse::<u32>().ok()?.checked_mul(factor)?;
    Minutes::new(minutes.into()).ok()
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `serialize_with` passes the field by reference"
)]
fn write<S>(minutes: &Minutes, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    if minutes.get().is_multiple_of(PER_HOUR) {
        serializer.collect_str(&format_args!("{}h", minutes.get() / PER_HOUR))
    } else {
        serializer.collect_str(&format_args!("{minutes}m"))
    }
}

fn read<'de, D>(deserializer: D) -> Result<Minutes, D::Error>
where
    D: Deserializer<'de>,
{
    let text = String::deserialize(deserializer)?;
    parsed(&text).ok_or_else(|| {
        de::Error::custom(format_args!(
            "\"{text}\" is no refresh interval: {MIN_MINUTES} to {MAX_MINUTES} minutes such as \"45m\" or \"3h\""
        ))
    })
}

/// A switch as a boolean. Without this module it is `"on"` or `"off"`.
pub mod as_bool {
    use serde::{Deserialize as _, Deserializer};

    use super::Toggle;

    /// Writes `true` or `false`.
    ///
    /// # Errors
    ///
    /// The serializer's own error, when it refuses the value.
    pub fn serialize<S>(toggle: &Toggle, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_bool(toggle.is_on())
    }

    /// Reads `true` or `false`.
    ///
    /// # Errors
    ///
    /// The deserializer's own error, when the value is neither.
    pub fn deserialize<'de, D>(deserializer: D) -> Result<Toggle, D::Error>
    where
        D: Deserializer<'de>,
    {
        bool::deserialize(deserializer).map(Toggle::from_on)
    }
}

/// A switch as a boolean, `null` while it is unset.
pub mod option_as_bool {
    use serde::{Deserialize as _, Deserializer, Serializer};

    use super::Toggle;

    /// Writes `true`, `false` or `null`.
    ///
    /// # Errors
    ///
    /// The serializer's own error, when it refuses the value.
    pub fn serialize<S>(toggle: &Option<Toggle>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match toggle {
            Some(toggle) => serializer.serialize_some(&toggle.is_on()),
            None => serializer.serialize_none(),
        }
    }

    /// Reads `true`, `false` or `null`.
    ///
    /// # Errors
    ///
    /// The deserializer's own error, when the value is none of those.
    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<Toggle>, D::Error>
    where
        D: Deserializer<'de>,
    {
        Option::<bool>::deserialize(deserializer).map(|on| on.map(Toggle::from_on))
    }
}

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, strum::IntoStaticStr)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Toggle {
    On,
    Off,
}

impl Toggle {
    pub const fn from_on(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }

    pub const fn is_on(self) -> bool {
        matches!(self, Self::On)
    }

    #[must_use = "returns the new value, the old one stays as it was"]
    pub const fn flipped(self) -> Self {
        match self {
            Self::On => Self::Off,
            Self::Off => Self::On,
        }
    }
}

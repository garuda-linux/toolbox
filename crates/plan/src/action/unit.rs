//! What a unit action does to its units and which service manager owns
//! them.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

/// A one-off operation on running units. Enabling and masking are states
/// and go through the queue instead. Its string is the systemctl verb, also
/// the stable id for the UI.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case", const_into_str)]
pub enum UnitOperation {
    Start,
    Stop,
    Restart,
    Reload,
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case", const_into_str)]
pub enum UnitScope {
    System,
    User,
}

impl UnitScope {
    /// The user's own units for `user`, else the system's, as the
    /// `--user` flag and the Services setting say it.
    pub const fn from_user(user: bool) -> Self {
        if user { Self::User } else { Self::System }
    }
}

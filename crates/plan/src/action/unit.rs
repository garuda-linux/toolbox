//! What a unit action does to its units and which service manager owns
//! them.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{TargetList, names, run, systemctl};
use crate::UnitName;
use crate::procedure::{Builtin, Command, Invocation};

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

impl UnitOperation {
    /// The operation on `units` of the manager `flags` picks.
    pub(super) fn on(self, flags: &[&str], units: &TargetList<UnitName>) -> Vec<Invocation> {
        let operated = run(on_all(flags, &[self.into_str()], units));

        match self {
            Self::Start | Self::Restart => vec![operated, watch_start(flags, units)],
            Self::Stop | Self::Reload => vec![operated],
        }
    }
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

/// Looks whether one of `units` of the manager `flags` picks fails right
/// after its start.
pub(super) fn watch_start(flags: &[&str], units: &TargetList<UnitName>) -> Invocation {
    let show = ["show", "--property=Id,ActiveState,Type"];
    Invocation::Builtin(Builtin::WatchStart(on_all(flags, &show, units)))
}

/// The `--` keeps a unit name from being read as an option.
fn on_all(flags: &[&str], verb: &[&str], units: &TargetList<UnitName>) -> Command {
    systemctl([])
        .args(flags.iter().copied())
        .args(verb.iter().copied())
        .arg("--")
        .args(names(units))
}

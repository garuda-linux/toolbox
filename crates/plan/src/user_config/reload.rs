//! Programs that read their config only at start or on request, told to
//! read it again after an edit. A closed set, so a catalog can name one but
//! never pass a command.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::procedure::{Command, Program};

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
    strum::VariantArray,
    strum::IntoStaticStr,
    strum::EnumString,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case", const_into_str)]
pub enum ConfigReload {
    /// KWin reads `kwinrc` again on its `reloadConfig` signal, the same one
    /// Plasma's settings send.
    Kwin,
}

impl ConfigReload {
    /// dbus-send ships with dbus itself, so no extra tool is needed.
    pub fn command(self) -> Command {
        match self {
            Self::Kwin => Command::new(Program::DbusSend).args([
                "--session",
                "--type=signal",
                "/KWin",
                "org.kde.KWin.reloadConfig",
            ]),
        }
    }
}

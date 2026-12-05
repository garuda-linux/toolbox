#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Upgrader {
    /// Garuda's wrapper: snapshots, keyrings and hooks included. Mirrors
    /// are refreshed on their own, so it skips them.
    GarudaUpdate,
    /// The same for a caller nobody answers, such as a script: with
    /// garuda-update's own `--noconfirm`.
    GarudaUpdateUnattended,
    /// Plain pacman on systems without garuda-update.
    Pacman,
}

/// Who answers pacman's questions when a repair script of `garuda-update
/// remote` upgrades the system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Questions {
    /// The user, in the terminal the step runs in.
    Asked,
    /// garuda-update itself, as with its `--noconfirm`, for a caller
    /// nobody answers. The script's own "Are you sure?" still asks.
    Answered,
}

/// The repair scripts `garuda-update remote` fetches and runs. Its string
/// is the argument garuda-update takes, also the stable id for the UI.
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
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case", const_into_str)]
pub enum RemoteAction {
    Fix,
    Keyring,
    #[strum(serialize = "fullfix")]
    FullFix,
    ResetAudio,
    ResetSnapper,
    Reinstall,
}

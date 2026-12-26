//! The Services page's rows: systemd units with their states.

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use toolbox_plan::{Toggle, UnitName, ini};
use toolbox_text::OutsideText;

/// The folder `systemctl mask` writes its link to for system units.
pub const SYSTEM_UNIT_FOLDER: &str = "/etc/systemd/system";

/// The same for the user's units, below the home folder.
pub const USER_UNIT_FOLDER: &str = ".config/systemd/user";

/// Services, sockets and timers, the units a user starts and stops.
const LISTED_TYPES: [&str; 3] = [".service", ".socket", ".timer"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, strum::EnumString, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase", const_into_str)]
pub enum ActiveState {
    Active,
    Reloading,
    Inactive,
    Failed,
    Activating,
    Deactivating,
    /// systemd cleans the unit's runtime or state folders.
    Maintenance,
    /// A mount unit's images are refreshed in place.
    Refreshing,
    /// A state newer than this app.
    Other,
}

impl ActiveState {
    /// A state this app does not know is [`Self::Other`].
    pub fn parse(text: &str) -> Self {
        text.parse().unwrap_or(Self::Other)
    }

    /// Whether the unit runs no process, a failed one included.
    pub const fn is_stopped(self) -> bool {
        match self {
            Self::Inactive | Self::Failed => true,
            Self::Active
            | Self::Reloading
            | Self::Activating
            | Self::Deactivating
            | Self::Maintenance
            | Self::Refreshing
            | Self::Other => false,
        }
    }
}

/// The state of a unit's file, as `systemctl list-unit-files` shows it.
/// Runtime variants count as their persistent ones, the page offers the
/// same actions for both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, strum::EnumString, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase", const_into_str)]
pub enum FileState {
    #[strum(to_string = "enabled", serialize = "enabled-runtime")]
    Enabled,
    Disabled,
    Static,
    Masked,
    /// The mask's link lies in `/run`, put there by a program or at boot.
    #[strum(to_string = "masked-runtime")]
    MaskedRuntime,
    Indirect,
    Generated,
    /// Its file lies outside the unit folders and is linked in.
    #[strum(to_string = "linked", serialize = "linked-runtime")]
    Linked,
    Alias,
    /// Made at runtime, gone after a restart.
    Transient,
    /// systemd could not read the file.
    Bad,
    /// A state newer than this app.
    Other,
    /// No unit file was listed for the unit.
    Unknown,
}

/// Whether a unit is masked, and whether `systemctl unmask` lifts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitMask {
    Off,
    /// Made by `systemctl mask`, which lasts until it is taken back.
    Lasting,
    /// [`FileState::MaskedRuntime`]: `systemctl unmask` leaves it.
    Runtime,
}

impl FileState {
    /// A state this app does not know is [`Self::Other`].
    pub fn parse(text: &str) -> Self {
        match text.parse() {
            Ok(
                state @ (Self::Enabled
                | Self::Disabled
                | Self::Static
                | Self::Masked
                | Self::MaskedRuntime
                | Self::Indirect
                | Self::Generated
                | Self::Linked
                | Self::Alias
                | Self::Transient
                | Self::Bad),
            ) => state,
            // `unknown` is this app's word for a unit without a file,
            // never one systemd lists.
            Ok(Self::Other | Self::Unknown) | Err(_) => Self::Other,
        }
    }

    pub const fn mask(self) -> UnitMask {
        match self {
            Self::Masked => UnitMask::Lasting,
            Self::MaskedRuntime => UnitMask::Runtime,
            Self::Enabled
            | Self::Disabled
            | Self::Static
            | Self::Indirect
            | Self::Generated
            | Self::Linked
            | Self::Alias
            | Self::Transient
            | Self::Bad
            | Self::Other
            | Self::Unknown => UnitMask::Off,
        }
    }
}

impl UnitMask {
    pub const fn is_on(self) -> bool {
        matches!(self, Self::Lasting | Self::Runtime)
    }

    /// The mask once a queued change of it is applied.
    #[must_use = "returns the mask after the change"]
    pub const fn after(self, wish: Option<Toggle>) -> Self {
        match wish {
            Some(Toggle::On) => Self::Lasting,
            Some(Toggle::Off) => Self::Off,
            None => self,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitInfo {
    pub name: UnitName,
    /// From the unit file, so untrusted text.
    pub description: OutsideText,
    pub active: ActiveState,
    /// The type specific state (`running`, `exited`, `listening`, …).
    pub sub_state: String,
    pub file_state: FileState,
    pub reload: Reload,
    /// The file systemd reads the unit from, `None` for a unit without one.
    pub file: Option<PathBuf>,
}

/// systemd's `CanReload` of a unit. Only a running unit is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reload {
    Supported,
    Unsupported,
    /// Not asked, or the answer did not come.
    Unknown,
}

impl From<bool> for Reload {
    fn from(can_reload: bool) -> Self {
        if can_reload {
            Self::Supported
        } else {
            Self::Unsupported
        }
    }
}

/// Whether the page lists units of the type `unit` ends in.
pub fn is_listed_type(unit: &str) -> bool {
    LISTED_TYPES.iter().any(|suffix| unit.ends_with(suffix))
}

/// `Description=` of a unit file's `[Unit]` section, for a unit systemd
/// has not loaded. The last assignment counts, an empty one resets it.
pub fn unit_file_description(text: &str) -> Option<OutsideText> {
    ini::value(text, "Unit", "Description")
        .filter(|value| !value.is_empty())
        .map(unit_description)
}

/// A unit's description on one line. `plain` drops a tab as every other
/// control character, which would join the words around it.
pub fn unit_description(text: &str) -> OutsideText {
    let words: Vec<_> = text.split('\t').filter(|part| !part.is_empty()).collect();

    toolbox_text::plain(&words.join(" "))
}

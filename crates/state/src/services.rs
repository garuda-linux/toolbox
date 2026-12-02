//! The Services page's rows: systemd units with their states.

use toolbox_plan::UnitName;
use toolbox_text::OutsideText;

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
    #[strum(to_string = "masked", serialize = "masked-runtime")]
    Masked,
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

impl FileState {
    /// A state this app does not know is [`Self::Other`].
    pub fn parse(text: &str) -> Self {
        match text.parse() {
            Ok(
                state @ (Self::Enabled
                | Self::Disabled
                | Self::Static
                | Self::Masked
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
}

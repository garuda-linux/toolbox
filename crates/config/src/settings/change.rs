use toolbox_plan::SchemeId;

use super::{Language, LogLevel, Settings};
use crate::RefreshInterval;

/// One key of the settings file with its new value, so a writer saves its
/// change alone and the keys another process wrote stay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingChange {
    Language(Option<Language>),
    Refresh(RefreshInterval),
    UserUnits(bool),
    CopyReports(bool),
    Aur(bool),
    BlurDesktop(bool),
    LogLevel(LogLevel),
    DarkScheme(Option<SchemeId>),
    LightScheme(Option<SchemeId>),
}

impl SettingChange {
    pub fn apply(&self, settings: &mut Settings) {
        match self {
            Self::Language(language) => settings.general.language.clone_from(language),
            Self::Refresh(interval) => settings.status.set(*interval),
            Self::UserUnits(on) => settings.services.show_user_units = *on,
            Self::CopyReports(on) => settings.diagnostics.copy_to_clipboard = *on,
            Self::Aur(on) => settings.packages.show_aur = *on,
            Self::BlurDesktop(on) => settings.window.blur_desktop = *on,
            Self::LogLevel(level) => settings.general.log_level = *level,
            Self::DarkScheme(id) => settings.colours.dark_scheme.clone_from(id),
            Self::LightScheme(id) => settings.colours.light_scheme.clone_from(id),
        }
    }
}

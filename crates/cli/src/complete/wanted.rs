//! The kind of names an argument wants, read from the words typed so far.

use clap::ValueEnum as _;
use toolbox_plan::UnitScope;

use super::{Names, Shade};
use crate::args::{BootKey, SettingKey};

pub(super) fn wanted(names: Names, words: &[String]) -> Option<Names> {
    match names {
        Names::Services(_, masking) => Some(Names::Services(
            UnitScope::from_user(words.iter().any(|word| word == "--user")),
            masking,
        )),
        Names::BootValues => boot_values(words),
        Names::SettingValues => setting_values(words),
        Names::BootEntries => (boot_key(words) == Some(BootKey::Default)).then_some(names),
        Names::OfferedPackages | Names::InstalledPackages => {
            if words.iter().any(|word| word == "--aur") {
                Some(Names::AurPackages)
            } else {
                Some(names)
            }
        }
        Names::AurPackages
        | Names::Switches
        | Names::Apps
        | Names::Kernels
        | Names::InstalledKernels
        | Names::Languages
        | Names::Locales
        | Names::Users
        | Names::Groups
        | Names::ConfigFiles
        | Names::Tasks
        | Names::Drivers
        | Names::Pages
        | Names::AppCategories
        | Names::Shells
        | Names::OnOff
        | Names::LogLevels
        | Names::BootKeys
        | Names::SettingKeys
        | Names::LanguagePacks(_)
        | Names::ColourSchemes(_)
        | Names::GuidePages
        | Names::SetupChoices
        | Names::KernelParameters
        | Names::ResetEntries
        | Names::InstalledApps
        | Names::EnabledLocales
        | Names::PlymouthThemes
        | Names::UpdateCheckWords
        | Names::Pictures => Some(names),
    }
}

/// The key of `boot set`, read as the enum the command takes.
fn boot_key(words: &[String]) -> Option<BootKey> {
    BootKey::from_str(after_set(words)?, false).ok()
}

/// The key of `settings set`, read as the enum the command takes.
fn setting_key(words: &[String]) -> Option<SettingKey> {
    SettingKey::from_str(after_set(words)?, false).ok()
}

fn boot_values(words: &[String]) -> Option<Names> {
    match boot_key(words)? {
        BootKey::Default => Some(Names::BootEntries),
        BootKey::Remember
        | BootKey::Submenus
        | BootKey::OsProber
        | BootKey::Quiet
        | BootKey::Splash
        | BootKey::MitigationsOff
        | BootKey::Sysrq => Some(Names::OnOff),
        BootKey::Background | BootKey::Theme => Some(Names::Pictures),
        BootKey::Plymouth => Some(Names::PlymouthThemes),
        BootKey::Timeout | BootKey::Editor | BootKey::AutoEntries | BootKey::AutoFirmware => None,
    }
}

fn setting_values(words: &[String]) -> Option<Names> {
    match setting_key(words)? {
        SettingKey::StartAtLogin
        | SettingKey::UserServices
        | SettingKey::CopyReports
        | SettingKey::BlurDesktop
        | SettingKey::Aur => Some(Names::OnOff),
        SettingKey::LogLevel => Some(Names::LogLevels),
        SettingKey::DarkScheme => Some(Names::ColourSchemes(Shade::Dark)),
        SettingKey::LightScheme => Some(Names::ColourSchemes(Shade::Light)),
        SettingKey::Language => Some(Names::Languages),
        SettingKey::UpdateCheck => Some(Names::UpdateCheckWords),
    }
}

fn after_set(words: &[String]) -> Option<&str> {
    words
        .iter()
        .skip_while(|word| *word != "set")
        .nth(1)
        .map(String::as_str)
}

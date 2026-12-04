use toolbox_plan::SchemeId;

use super::super::{Language, LogLevel, SettingChange, Settings};
use super::refresh::every;
use crate::RefreshInterval;

#[test]
fn a_change_sets_its_one_key_and_keeps_the_others() {
    let mut settings = Settings::default();
    settings.packages.show_aur = true;
    settings.general.log_level = LogLevel::Debug;

    SettingChange::Language(Some(Language::new("de").unwrap())).apply(&mut settings);

    let mut wanted = Settings::default();
    wanted.packages.show_aur = true;
    wanted.general.log_level = LogLevel::Debug;
    wanted.general.language = Some(Language::new("de").unwrap());
    assert_eq!(settings, wanted);
}

#[test]
fn each_scheme_change_reaches_its_own_mode() {
    let nord = SchemeId::new("nord").unwrap();
    let mut settings = Settings::default();

    SettingChange::LightScheme(Some(nord.clone())).apply(&mut settings);

    assert_eq!(settings.colours.light_scheme, Some(nord));
    assert_eq!(settings.colours.dark_scheme, None);
}

#[test]
fn turning_the_checks_off_keeps_their_minutes() {
    let mut settings = Settings::default();

    SettingChange::Refresh(every(45)).apply(&mut settings);
    SettingChange::Refresh(RefreshInterval::Off).apply(&mut settings);

    assert_eq!(settings.status.refresh(), RefreshInterval::Off);
    assert_eq!(settings.status.minutes().get(), 45);
}

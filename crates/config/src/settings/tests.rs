mod change;
mod levels;
mod refresh;
mod update;

use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use toolbox_plan::SchemeId;

use self::refresh::every;
use super::{Language, Loaded, LogLevel, Settings, SettingsError};

fn load(text: &str) -> Loaded {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    fs::write(&path, text).unwrap();

    Settings::load(&path)
}

#[test]
fn defaults_follow_the_system() {
    let settings = Settings::default();

    assert_eq!(settings.general.language, None);
    assert_eq!(settings.general.log_level, LogLevel::Info);
    assert!(!settings.diagnostics.copy_to_clipboard);
    assert!(!settings.services.show_user_units);
    assert!(!settings.packages.show_aur);
    assert_eq!(settings.status.refresh(), every(60));
}

#[test]
fn a_missing_file_gives_defaults_without_a_problem() {
    let dir = tempfile::tempdir().unwrap();
    let loaded = Settings::load(&dir.path().join("settings.toml"));

    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded.problem.is_none());
}

#[test]
fn a_broken_file_gives_defaults_and_says_why() {
    let loaded = load("[general\nlog_level = ");

    assert_eq!(loaded.settings, Settings::default());
    let problem = loaded.problem.unwrap().to_string();
    assert!(problem.contains("settings.toml"), "{problem}");
}

#[test]
fn a_partial_file_keeps_defaults_for_the_rest() {
    let loaded = load("[general]\nlanguage = \"de\"\n");

    assert_eq!(
        loaded.settings.general.language,
        Some(Language::new("de").unwrap())
    );
    assert_eq!(loaded.settings.general.log_level, LogLevel::Info);
}

#[test]
fn a_setting_an_older_version_wrote_is_ignored_without_a_problem() {
    let loaded = load(
        "[general]\nlanguage = \"de\"\n[appearance]\nblur = \"off\"\nshow_main_links = false\n",
    );

    assert!(loaded.problem.is_none(), "{:?}", loaded.problem);
    assert_eq!(
        loaded.settings.general.language,
        Some(Language::new("de").unwrap())
    );

    let written = toml::to_string(&loaded.settings).unwrap();
    assert!(!written.contains("appearance"), "{written}");
    assert!(!written.contains("blur = "), "{written}");
}

#[test]
fn saved_settings_load_back_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested/settings.toml");
    let mut settings = Settings::default();
    settings.general.language = Some(Language::new("pt_BR").unwrap());
    settings.general.log_level = LogLevel::Debug;
    settings.diagnostics.copy_to_clipboard = true;
    settings.packages.show_aur = true;
    settings.status.set(every(360));

    Settings::update(&path, |saved| *saved = settings.clone()).unwrap();

    let loaded = Settings::load(&path);
    assert!(loaded.problem.is_none());
    assert_eq!(loaded.settings, settings);
}

#[test]
fn an_invalid_language_in_the_file_is_a_problem() {
    let loaded = load("[general]\nlanguage = \"../../etc\"\n");

    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded.problem.is_some());
}

#[test]
fn languages_are_short_locale_codes() {
    for code in ["en", "de", "pt_BR", "zh_CN", "sr-Latn"] {
        Language::new(code).unwrap();
    }

    for code in ["", "e", "../x", "de DE", "a-very-long-language-tag"] {
        Language::new(code).unwrap_err();
    }
}

#[test]
fn an_unknown_refresh_interval_is_a_problem_like_any_bad_value() {
    let loaded = load("[status]\nrefresh = \"soon\"\n");

    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded.problem.is_some());
}

#[test]
fn one_bad_field_keeps_the_valid_ones() {
    let loaded = load("[general]\nlanguage = \"de\"\n[status]\nrefresh = \"soon\"\n");

    assert_eq!(
        loaded.settings.general.language,
        Some(Language::new("de").unwrap())
    );
    assert_eq!(loaded.settings.status.refresh(), every(60));
    assert!(loaded.problem.is_some());
}

#[test]
fn a_bad_field_does_not_take_its_section_neighbours_with_it() {
    let loaded =
        load("[general]\nlanguage = \"de\"\nlog_level = \"loud\"\n[status]\nrefresh = \"soon\"\n");

    assert_eq!(
        loaded.settings.general.language,
        Some(Language::new("de").unwrap())
    );
    assert_eq!(loaded.settings.general.log_level, LogLevel::Info);
    assert_eq!(loaded.settings.status.refresh(), every(60));
    assert!(loaded.problem.is_some());
}

#[test]
fn an_unknown_key_is_not_settings_and_does_not_disturb_them() {
    let loaded = load("[general]\nlanguage = \"de\"\nsomething_new = 1\n[elsewhere]\nx = 2\n");

    assert_eq!(loaded.settings.general.log_level, LogLevel::Info);
    assert_eq!(
        loaded.settings.general.language,
        Some(Language::new("de").unwrap())
    );
}

#[test]
fn every_log_level_maps_to_a_tracing_filter() {
    use tracing::level_filters::LevelFilter;

    assert_eq!(LevelFilter::from(LogLevel::Error), LevelFilter::ERROR);
    assert_eq!(LevelFilter::from(LogLevel::Warn), LevelFilter::WARN);
    assert_eq!(LevelFilter::from(LogLevel::Info), LevelFilter::INFO);
    assert_eq!(LevelFilter::from(LogLevel::Debug), LevelFilter::DEBUG);
    assert_eq!(LevelFilter::from(LogLevel::Trace), LevelFilter::TRACE);
}

#[test]
fn a_language_prints_its_code() {
    assert_eq!(Language::new("pt_BR").unwrap().to_string(), "pt_BR");
}

#[test]
fn an_unreadable_file_is_a_problem_not_a_panic() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("file");
    fs::write(&blocker, "").unwrap();
    let loaded = Settings::load(&blocker.join("settings.toml"));

    assert_eq!(loaded.settings, Settings::default());
    assert!(
        loaded
            .problem
            .unwrap()
            .to_string()
            .contains("settings.toml")
    );
}

/// The lock file is there already, so only the save meets the folder that
/// takes no new file. Root writes there anyway.
#[test]
fn an_unwritable_folder_fails_saving() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("closed");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("settings.toml.lock"), "").unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();

    let saved = Settings::update(&folder.join("settings.toml"), |settings| {
        settings.packages.show_aur = true;
    });

    let writes_anyway = fs::write(folder.join("probe"), "").is_ok();

    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();

    if !writes_anyway {
        assert!(
            matches!(saved, Err(SettingsError::Write { path: _, error: _ })),
            "{saved:?}"
        );
    }
}

#[test]
fn a_refresh_outside_five_minutes_to_a_day_is_a_problem() {
    for text in ["4m", "0m", "1441m", "25h", "-5m", "m"] {
        let read: Result<Settings, _> =
            toml::from_str(&format!("[status]\nrefresh = \"{text}\"\n"));

        assert!(read.is_err(), "{text}");
    }
}

#[test]
fn hours_read_as_their_minutes() {
    let settings: Settings = toml::from_str("[status]\nrefresh = \"3h\"\n").unwrap();

    assert_eq!(settings.status.refresh(), every(180));
}

#[test]
fn the_aur_shows_only_once_turned_on() {
    let loaded = load("[packages]\nshow_aur = true\n");

    assert!(loaded.problem.is_none());
    assert!(loaded.settings.packages.show_aur);
    assert!(!load("").settings.packages.show_aur);
}

#[test]
fn the_colour_schemes_follow_the_desktop_until_one_is_picked() {
    let settings = Settings::default();
    assert_eq!(settings.colours.dark_scheme, None);
    assert_eq!(settings.colours.light_scheme, None);

    let loaded = load("[colours]\ndark_scheme = \"nord\"\nlight_scheme = \"catppuccin-latte\"\n");
    assert!(loaded.problem.is_none(), "{:?}", loaded.problem);
    assert_eq!(
        loaded
            .settings
            .colours
            .dark_scheme
            .as_ref()
            .map(SchemeId::as_str),
        Some("nord")
    );
    assert_eq!(
        loaded
            .settings
            .colours
            .light_scheme
            .as_ref()
            .map(SchemeId::as_str),
        Some("catppuccin-latte")
    );
}

#[test]
fn a_bad_scheme_id_follows_the_desktop_and_keeps_the_rest() {
    let loaded = load("[colours]\ndark_scheme = \"Nord!\"\nlight_scheme = \"nord-light\"\n");

    assert!(loaded.problem.is_some());
    assert_eq!(loaded.settings.colours.dark_scheme, None);
    assert_eq!(
        loaded.settings.colours.light_scheme,
        Some(SchemeId::new("nord-light").unwrap())
    );
}

#[test]
fn the_desktop_blur_is_off_unless_the_file_turns_it_on() {
    let on = load("[window]\nblur_desktop = true\n");

    assert!(on.problem.is_none());
    assert!(on.settings.window.blur_desktop);
    assert!(
        !load("[general]\nlog_level = \"info\"\n")
            .settings
            .window
            .blur_desktop
    );
}

#[test]
fn settings_that_cannot_be_encoded_are_printed_once_and_are_no_source() {
    use core::error::Error as _;

    let cause = toml::to_string(&1_u8).unwrap_err();
    let words = cause.to_string();
    let error = SettingsError::from(cause);

    assert_eq!(
        error.to_string(),
        format!("cannot encode the settings: {words}")
    );
    assert!(error.source().is_none());
}

/// A FIFO would block the read until a writer came.
#[test]
fn a_settings_file_that_is_no_regular_file_gives_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &path,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();

    let loaded = Settings::load(&path);

    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded.problem.is_some());
}

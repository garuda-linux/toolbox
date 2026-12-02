mod change;
mod levels;
mod update;

use core::time::Duration;
use std::fs;

use toolbox_plan::{SchemeId, Toggle};

use super::{Language, Loaded, LogLevel, Settings};
use crate::RefreshInterval;

const INTERVALS: [(RefreshInterval, &str, Option<u64>); 8] = [
    (RefreshInterval::Off, "off", None),
    (RefreshInterval::Minutes(5), "5m", Some(300)),
    (RefreshInterval::Minutes(30), "30m", Some(1_800)),
    (RefreshInterval::Minutes(45), "45m", Some(2_700)),
    (RefreshInterval::Minutes(60), "1h", Some(3_600)),
    (RefreshInterval::Minutes(90), "90m", Some(5_400)),
    (RefreshInterval::Minutes(360), "6h", Some(21_600)),
    (RefreshInterval::Minutes(1440), "24h", Some(86_400)),
];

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
    assert_eq!(settings.status.refresh, RefreshInterval::Minutes(60));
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
    settings.status.refresh = RefreshInterval::Minutes(360);

    settings.save(&path).unwrap();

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
fn refresh_intervals_read_from_their_short_names() {
    for (interval, text, _) in INTERVALS {
        let settings: Settings =
            toml::from_str(&format!("[status]\nrefresh = \"{text}\"\n")).unwrap();

        assert_eq!(settings.status.refresh, interval, "{text}");
    }
}

#[test]
fn refresh_intervals_write_their_short_names() {
    for (interval, text, _) in INTERVALS.into_iter().skip(1) {
        let mut settings = Settings::default();
        settings.status.set(interval);

        let written = toml::to_string_pretty(&settings).unwrap();

        assert!(written.contains("automatic = true"), "{written}");
        assert!(
            written.contains(&format!("refresh = \"{text}\"")),
            "{written}"
        );
    }
}

#[test]
fn checks_turned_off_keep_their_minutes_in_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut settings = Settings::default();
    settings.status.set(RefreshInterval::Minutes(30));
    settings.status.set(RefreshInterval::Off);

    settings.save(&path).unwrap();

    let written = fs::read_to_string(&path).unwrap();
    assert!(written.contains("automatic = false"), "{written}");
    assert!(written.contains("refresh = \"30m\""), "{written}");

    let loaded = Settings::load(&path);
    assert!(loaded.problem.is_none(), "{:?}", loaded.problem);
    assert_eq!(loaded.settings.status.refresh, RefreshInterval::Off);
    assert_eq!(
        loaded.settings.status.turned(Toggle::On),
        RefreshInterval::Minutes(30)
    );
}

#[test]
fn the_flag_reads_beside_the_minutes() {
    let off = load("[status]\nautomatic = false\nrefresh = \"45m\"\n");
    let on = load("[status]\nautomatic = true\nrefresh = \"45m\"\n");

    assert!(off.problem.is_none(), "{:?}", off.problem);
    assert_eq!(off.settings.status.refresh, RefreshInterval::Off);
    assert_eq!(off.settings.status.minutes(), 45);
    assert_eq!(on.settings.status.refresh, RefreshInterval::Minutes(45));
}

#[test]
fn an_older_file_without_the_flag_still_reads() {
    let off = load("[status]\nrefresh = \"off\"\n");
    let timed = load("[status]\nrefresh = \"45m\"\n");

    assert!(off.problem.is_none(), "{:?}", off.problem);
    assert_eq!(off.settings.status.refresh, RefreshInterval::Off);
    assert_eq!(off.settings.status.minutes(), 60);
    assert!(timed.problem.is_none(), "{:?}", timed.problem);
    assert_eq!(timed.settings.status.refresh, RefreshInterval::Minutes(45));
}

#[test]
fn an_older_off_beside_a_bad_field_stays_off() {
    let loaded = load("[general]\nlog_level = \"loud\"\n[status]\nrefresh = \"off\"\n");

    assert!(loaded.problem.is_some());
    assert_eq!(loaded.settings.status.refresh, RefreshInterval::Off);
}

#[test]
fn refresh_intervals_give_their_period() {
    for (interval, text, seconds) in INTERVALS {
        assert_eq!(
            interval.period(),
            seconds.map(Duration::from_secs),
            "{text}"
        );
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
    assert_eq!(loaded.settings.status.refresh, RefreshInterval::Minutes(60));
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
    assert_eq!(loaded.settings.status.refresh, RefreshInterval::Minutes(60));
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

#[test]
fn an_unwritable_file_fails_saving() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("file");
    fs::write(&blocker, "").unwrap();

    Settings::default()
        .save(&blocker.join("settings.toml"))
        .unwrap_err();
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

    assert_eq!(settings.status.refresh, RefreshInterval::Minutes(180));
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
    let error = super::SettingsError::from(cause);

    assert_eq!(
        error.to_string(),
        format!("cannot encode the settings: {words}")
    );
    assert!(error.source().is_none());
}

mod dry_run;

use toolbox_catalog::ColourSchemeCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::SettingKey;
use toolbox_config::{LogLevel, RefreshInterval, SettingChange, Settings};

use super::{SettingError, change, rows, set_in_file, value};
use crate::out::{Out, OutputSettings};

#[test]
fn every_setting_reads_back_what_it_was_set_to() {
    let cases = [
        (SettingKey::Language, "de-DE"),
        (SettingKey::UpdateCheck, "30"),
        (SettingKey::UserServices, "on"),
        (SettingKey::CopyReports, "on"),
        (SettingKey::Aur, "on"),
        (SettingKey::BlurDesktop, "off"),
        (SettingKey::LogLevel, "debug"),
        (SettingKey::DarkScheme, "nord"),
        (SettingKey::LightScheme, "catppuccin-latte"),
    ];

    for (key, wanted) in cases {
        let changed = applied(Settings::default(), key, wanted);
        assert_eq!(value(&changed, key, false), wanted, "{key:?}");
    }
}

#[test]
fn the_system_language_and_no_update_check_have_words() {
    assert_eq!(
        change(SettingKey::Language, "system", &schemes()),
        Ok(SettingChange::Language(None))
    );
    assert_eq!(
        change(SettingKey::UpdateCheck, "never", &schemes()),
        Ok(SettingChange::Refresh(RefreshInterval::Off))
    );
}

fn applied(mut settings: Settings, key: SettingKey, wanted: &str) -> Settings {
    change(key, wanted, &schemes())
        .unwrap()
        .apply(&mut settings);
    settings
}

#[test]
fn bad_values_say_what_they_should_have_been() {
    let refused = |key, value| change(key, value, &schemes()).unwrap_err();

    assert!(matches!(
        refused(SettingKey::LogLevel, "loud"),
        SettingError::LogLevel(_)
    ));
    assert!(matches!(
        refused(SettingKey::UpdateCheck, "soon"),
        SettingError::Minutes(_)
    ));
    assert!(matches!(
        refused(SettingKey::Language, "Deutsch!"),
        SettingError::Language {
            value: _,
            offered: _
        }
    ));
    assert_eq!(
        refused(SettingKey::StartAtLogin, "on"),
        SettingError::NotInFile
    );
}

#[test]
fn the_list_holds_every_setting_with_its_value() {
    let mut settings = Settings::default();
    settings.packages.show_aur = true;

    let listed = rows(&settings, true);
    assert_eq!(listed.len(), 10);
    assert!(
        listed
            .iter()
            .any(|row| row.key == SettingKey::Aur && row.value == "on")
    );
    assert!(
        listed
            .iter()
            .any(|row| row.key == SettingKey::StartAtLogin && row.value == "on")
    );
}

#[test]
fn one_setting_reads_as_json_like_a_row_of_the_list() {
    use toolbox_cli::args::Read;

    use super::setting_text;

    let text = setting_text(
        Read { json: true },
        &Settings::default(),
        SettingKey::Language,
        false,
    );

    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    let shown = value(&Settings::default(), SettingKey::Language, false);
    assert_eq!(
        parsed,
        serde_json::json!({ "schema": 1_u64, "id": "language", "value": shown })
    );

    let plain = setting_text(
        Read { json: false },
        &Settings::default(),
        SettingKey::Language,
        false,
    );

    assert_eq!(plain, format!("{}\n", parsed["value"].as_str().unwrap()));
}

#[test]
fn the_settings_list_has_a_summary_and_a_hint() {
    use super::setting_listing;

    let listed = rows(&Settings::default(), false);
    let listing = setting_listing(&listed.iter().collect::<Vec<_>>());
    assert_eq!(listing.summary.as_deref(), Some("10"));
    assert!(listing.hint.unwrap().contains("settings set"));
}

#[test]
fn each_setting_says_what_it_takes() {
    use super::setting_listing;

    let listed = rows(&Settings::default(), false);
    let listing = setting_listing(&listed.iter().collect::<Vec<_>>());
    let update_check = listing
        .rows
        .iter()
        .find(|row| row.cells[0] == "update-check")
        .unwrap();

    assert_eq!(
        update_check.cells[2],
        "Minutes between update checks (5 to 1440), or `never`"
    );
    assert!(listing.rows.iter().all(|row| !row.cells[2].is_empty()));
}

/// The value is a word of its own, the one `settings set log-level` takes,
/// never the program's name for it.
#[test]
fn every_log_level_reads_as_the_word_that_sets_it() {
    use toolbox_config::LogLevel;

    for level in [
        LogLevel::Error,
        LogLevel::Warn,
        LogLevel::Info,
        LogLevel::Debug,
        LogLevel::Trace,
    ] {
        assert_eq!(super::log_level(level.into()), Ok(level));
    }

    assert_eq!(<&str>::from(LogLevel::Warn), "warn");
}

fn schemes() -> ColourSchemeCatalog {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog");
    ColourSchemeCatalog::load(&dir).unwrap()
}

#[test]
fn system_takes_the_desktops_colours_back() {
    let mut settings = Settings::default();
    settings.colours.dark_scheme = Some(toolbox_plan::SchemeId::new("nord").unwrap());

    let changed = applied(settings, SettingKey::DarkScheme, "system");
    assert_eq!(changed.colours.dark_scheme, None);
    assert_eq!(value(&changed, SettingKey::DarkScheme, false), "system");
}

#[test]
fn a_scheme_must_be_one_of_the_catalog_for_its_mode() {
    for (key, odd) in [
        (SettingKey::DarkScheme, "solarized"),
        (SettingKey::DarkScheme, "catppuccin-latte"),
        (SettingKey::LightScheme, "nord"),
        (SettingKey::LightScheme, "Nord Light"),
    ] {
        let message = change(key, odd, &schemes()).unwrap_err().to_string();

        assert!(message.contains("system"), "{odd}: {message}");
    }
}

#[test]
fn a_refused_value_reads_as_before_the_error_type() {
    let refused = |key, value| change(key, value, &schemes()).unwrap_err().to_string();

    assert_eq!(
        refused(SettingKey::UpdateCheck, "soon"),
        "`soon` is no number of minutes, 5 to 1440, or never"
    );
    assert_eq!(
        refused(SettingKey::Aur, "maybe"),
        "`maybe` is neither on nor off"
    );
    assert_eq!(
        refused(SettingKey::StartAtLogin, "on"),
        "start at login is no setting of the file"
    );
}

/// A broken file under `--json` leaves standard output to the JSON of the
/// command, its note goes to standard error as an object.
#[test]
fn an_unusable_file_under_json_does_not_write_to_standard_output() {
    use crate::out::{Json, Out, OutputSettings};

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.toml");
    std::fs::write(&file, "this is = not [toml").unwrap();
    let problem = Settings::load(&file).problem.unwrap();

    let mut stdout = Vec::new();
    let settings = OutputSettings {
        json: Json::Read,
        ..OutputSettings::default()
    };

    super::unusable(&problem, &Out::new(&mut stdout, settings));

    assert_eq!(stdout, Vec::<u8>::new());
}

fn set_in(text: Option<&str>, key: SettingKey, value: &str) -> (Exit, Option<String>, Settings) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    if let Some(text) = text {
        std::fs::write(&path, text).unwrap();
    }

    let mut written = Vec::new();
    let exit = set_in_file(
        &path,
        key,
        value,
        &schemes(),
        &mut Out::new(&mut written, OutputSettings::default()),
    );

    let saved = std::fs::read_to_string(&path).ok();
    (exit, saved, Settings::load(&path).settings)
}

/// The window may have written another key since this command started.
#[test]
fn set_keeps_the_other_keys_of_the_file() {
    let (exit, _, saved) = set_in(
        Some("[general]\nlog_level = \"debug\"\n"),
        SettingKey::Aur,
        "on",
    );

    assert_eq!(exit, Exit::Success);
    assert_eq!(saved.general.log_level, LogLevel::Debug);
    assert!(saved.packages.show_aur);
}

/// Saving the defaults plus one key would lose every key of the file.
#[test]
fn set_refuses_a_file_it_cannot_understand_and_leaves_it() {
    let (exit, saved, _) = set_in(Some("[general\n"), SettingKey::Aur, "on");

    assert_eq!(exit, Exit::Failure);
    assert_eq!(saved.as_deref(), Some("[general\n"));
}

#[test]
fn set_refuses_a_wrong_value_before_it_touches_the_file() {
    let (exit, saved, _) = set_in(None, SettingKey::Aur, "maybe");

    assert_eq!(exit, Exit::Usage);
    assert_eq!(saved, None);
}

/// The window offers the languages it has texts for, and shows the
/// system's language for any other code.
#[test]
fn a_language_without_texts_is_refused_with_the_known_ones() {
    let known: Vec<String> = toolbox_services::i18n::offered()
        .iter()
        .map(|(code, _)| code.to_string())
        .collect();

    assert!(known.contains(&"de-DE".to_owned()), "{known:?}");
    assert!(known.contains(&"en-US".to_owned()), "{known:?}");

    for code in ["xx", "de"] {
        let (exit, saved, _) = set_in(None, SettingKey::Language, code);

        assert_eq!(exit, Exit::Usage, "{code}");
        assert_eq!(saved, None, "{code}");
        assert_eq!(
            change(SettingKey::Language, code, &schemes())
                .unwrap_err()
                .to_string(),
            format!("`{code}` is none of {} or system", known.join(", "))
        );
    }
}

#[test]
fn an_update_check_out_of_range_is_refused_with_its_range() {
    for minutes in ["0", "4", "1441"] {
        let (exit, saved, _) = set_in(None, SettingKey::UpdateCheck, minutes);

        assert_eq!(exit, Exit::Usage, "{minutes}");
        assert_eq!(saved, None, "{minutes}");
        assert_eq!(
            change(SettingKey::UpdateCheck, minutes, &schemes())
                .unwrap_err()
                .to_string(),
            format!("`{minutes}` is no number of minutes, 5 to 1440, or never")
        );
    }

    for minutes in ["5", "1440"] {
        assert_eq!(
            set_in(None, SettingKey::UpdateCheck, minutes).0,
            Exit::Success
        );
    }
}

#[test]
fn each_setting_is_named_as_clap_takes_it() {
    use clap::ValueEnum as _;

    for key in SettingKey::value_variants() {
        assert_eq!(key.to_possible_value().unwrap().get_name(), key.into_str());
    }
}

/// TOML's error spans lines. Only its first line is the error, the rest
/// would read as a hint, so its words go to `detail` for `-v`.
#[test]
fn a_file_it_cannot_understand_is_one_error_with_its_hint() {
    use crate::out::Json;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "[general\n").unwrap();

    let mut stdout = Vec::new();
    let settings = OutputSettings {
        json: Json::Read,
        ..OutputSettings::default()
    };

    let mut out = Out::new(&mut stdout, settings);
    set_in_file(&path, SettingKey::Aur, "on", &schemes(), &mut out);
    let kept = out.finish().kept;

    let said = serde_json::to_value(&kept[0]).unwrap();
    let message = said["message"].as_str().unwrap();
    assert!(!message.contains('\n'), "{message:?}");
    assert_eq!(
        said["hint"],
        "fix the file, or remove it to start from the defaults"
    );
    assert!(said["detail"].as_str().unwrap().contains('\n'), "{said}");
}

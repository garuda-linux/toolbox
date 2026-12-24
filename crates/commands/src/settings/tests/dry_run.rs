use toolbox_cli::Exit;
use toolbox_cli::args::SettingKey;
use toolbox_cli::output::GlyphEnv;

use super::set_at;
use crate::out::{Out, OutputSettings};

fn dry_run_under(settings: OutputSettings, key: SettingKey, value: &str) -> (Exit, String) {
    let mut written = Vec::new();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.toml");
    let out = &mut Out::new(&mut written, settings);
    let exit = set_at(&file, key, value, true, out);

    (exit, String::from_utf8(written).unwrap())
}

fn dry_run(key: SettingKey, value: &str) -> (Exit, String) {
    dry_run_under(OutputSettings::default(), key, value)
}

#[test]
fn a_dry_run_names_the_change_and_writes_nothing() {
    let (exit, out) = dry_run(SettingKey::Aur, "on");

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        out,
        "◆ Plan · 1 step\n└─ Change a setting of the toolbox\n   set aur to on\n\nhint: run it without --dry-run to carry it out\n"
    );
}

#[test]
fn the_plan_takes_its_signs_from_the_settings_not_the_locale_of_the_process() {
    let under = |lang: &str| {
        let glyphs = GlyphEnv::read(|key| match key {
            "LANG" => Some(lang.into()),
            "TERM" => Some("linux".into()),
            _ => None,
        });

        let settings = OutputSettings {
            glyphs,
            ..OutputSettings::default()
        };

        dry_run_under(settings, SettingKey::Aur, "on").1
    };

    assert!(under("C").starts_with("# Plan - 1 step\n`- Change"));
    assert!(under("C.UTF-8").starts_with("◆ Plan · 1 step\n└─ Change"));
}

#[test]
fn a_dry_run_refuses_a_wrong_value_as_the_change_does() {
    assert_eq!(dry_run(SettingKey::Aur, "maybe").0, Exit::Usage);
    assert_eq!(dry_run(SettingKey::StartAtLogin, "maybe").0, Exit::Usage);
    assert_eq!(dry_run(SettingKey::StartAtLogin, "off").0, Exit::Success);
}

/// The file keeps a number, so the plan names it as `settings get` does.
#[test]
fn a_dry_run_names_the_value_as_it_is_kept() {
    for typed in ["+30", "030"] {
        let (exit, out) = dry_run(SettingKey::UpdateCheck, typed);

        assert_eq!(exit, Exit::Success);
        assert!(out.contains("set update-check to 30\n"), "{out}");
    }
}

#[test]
fn every_example_of_the_help_sets_its_value() {
    let mut top = toolbox_cli::command();
    top.build();
    let help = top
        .find_subcommand("settings")
        .and_then(|settings| settings.find_subcommand("set"))
        .and_then(clap::Command::get_after_help)
        .unwrap()
        .to_string();

    let examples: Vec<&str> = help
        .lines()
        .filter(|line| line.contains("settings set"))
        .collect();

    assert!(!examples.is_empty(), "{help}");

    for example in examples {
        let words: Vec<&str> = example.split_whitespace().collect();
        let [.., key, value] = words[..] else {
            panic!("`{example}` names no key and value");
        };

        let key = <SettingKey as clap::ValueEnum>::from_str(key, false).unwrap();

        assert_eq!(
            dry_run_under(OutputSettings::default(), key, value).0,
            Exit::Success,
            "{example}"
        );
    }
}

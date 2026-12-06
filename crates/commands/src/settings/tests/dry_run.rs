use toolbox_cli::Exit;
use toolbox_cli::args::SettingKey;
use toolbox_cli::output::GlyphEnv;

use super::super::planned;
use super::schemes;
use crate::out::{Out, OutputSettings};

fn dry_run_under(settings: OutputSettings, key: SettingKey, value: &str) -> (Exit, String) {
    let mut written = Vec::new();
    let exit = planned(
        key,
        value,
        &schemes(),
        &mut Out::new(&mut written, settings),
    );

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

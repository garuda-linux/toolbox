use toolbox_cli::Exit;
use toolbox_cli::args::SettingKey;

use super::super::planned;
use super::schemes;
use crate::out::{Out, OutputSettings};

fn dry_run(key: SettingKey, value: &str) -> (Exit, String) {
    let mut written = Vec::new();
    let exit = planned(
        key,
        value,
        &schemes(),
        &mut Out::new(&mut written, OutputSettings::default()),
    );

    (exit, String::from_utf8(written).unwrap())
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
fn a_dry_run_refuses_a_wrong_value_as_the_change_does() {
    assert_eq!(dry_run(SettingKey::Aur, "maybe").0, Exit::Usage);
    assert_eq!(dry_run(SettingKey::StartAtLogin, "maybe").0, Exit::Usage);
    assert_eq!(dry_run(SettingKey::StartAtLogin, "off").0, Exit::Success);
}

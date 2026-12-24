use toolbox_cli::Exit;
use toolbox_cli::args::SettingKey;

use super::set_at;
use crate::out::{Out, OutputSettings};

fn set_to(text: &str, key: SettingKey, value: &str, dry_run: bool) -> (Exit, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.toml");
    std::fs::write(&file, text).unwrap();

    let mut written = Vec::new();
    let out = &mut Out::new(&mut written, OutputSettings::default());
    let exit = set_at(&file, key, value, dry_run, out);

    let saved = std::fs::read_to_string(&file).unwrap();
    (exit, String::from_utf8(written).unwrap(), saved)
}

#[test]
fn a_setting_set_to_its_value_has_nothing_to_do() {
    let file = "[general]\nlog_level = \"debug\"\n";

    for dry_run in [false, true] {
        assert_eq!(
            set_to(file, SettingKey::LogLevel, "debug", dry_run),
            (
                Exit::Success,
                "Nothing to do: log-level is debug already.\n".to_owned(),
                file.to_owned()
            )
        );
    }

    assert_eq!(
        set_to(file, SettingKey::StartAtLogin, "off", false).1,
        "Nothing to do: start-at-login is off already.\n"
    );
}

#[test]
fn a_new_value_is_still_set() {
    let (exit, said, saved) = set_to("", SettingKey::LogLevel, "debug", false);

    assert_eq!((exit, said.as_str()), (Exit::Success, ""));
    assert!(saved.contains("debug"), "{saved}");
}

/// The real `set` refuses a file it cannot understand, so the dry run
/// plans nothing it would refuse.
#[test]
fn a_dry_run_refuses_a_file_it_cannot_understand_as_the_change_does() {
    let broken = "[general\n";

    let (real, _, _) = set_to(broken, SettingKey::Aur, "on", false);
    let (dry, said, saved) = set_to(broken, SettingKey::Aur, "on", true);

    assert_eq!(real, Exit::Failure);
    assert_eq!(dry, real);
    assert!(!said.contains("Plan"), "{said}");
    assert_eq!(saved, broken);
}

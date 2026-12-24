use super::*;

#[test]
fn a_scheme_that_cannot_be_looked_up_does_not_blame_the_value() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.toml");
    let missing = ColourSchemeCatalog::load(dir.path());
    let autostart = Autostart::new(dir.path().join("autostart"), PathBuf::from("app.desktop"));

    let ends = |key, value: &str| {
        let args = SettingSet {
            key,
            value: value.to_owned(),
            dry_run: false,
        };

        let mut out = Vec::new();
        let mut errors = Vec::new();
        let mut both = Out::new(&mut out, OutputSettings::default()).with_errors(&mut errors);
        let exit = set(&args, &file, &autostart, &missing, &mut both);

        (exit, String::from_utf8(errors).unwrap())
    };

    let (exit, errors) = ends(SettingKey::DarkScheme, "nord");
    assert_eq!(exit, Exit::Unavailable);
    assert!(
        errors.contains("the colour schemes could not be read: "),
        "{errors}"
    );
    assert!(!errors.contains("nord"), "{errors}");

    assert_eq!(ends(SettingKey::DarkScheme, "system").0, Exit::Success);
    assert_eq!(ends(SettingKey::LogLevel, "debug").0, Exit::Success);
}

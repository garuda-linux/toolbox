use core::time::Duration;
use std::fs;

use super::super::{LogLevel, Settings, SettingsError};

/// The window wrote another key since this process read the file.
#[test]
fn an_update_keeps_what_another_writer_changed_meanwhile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    fs::write(&path, "[general]\nlog_level = \"debug\"\n").unwrap();

    Settings::update(&path, |settings| settings.packages.show_aur = true).unwrap();

    let saved = Settings::load(&path).settings;
    assert_eq!(saved.general.log_level, LogLevel::Debug);
    assert!(saved.packages.show_aur);
}

#[test]
fn an_update_of_a_missing_file_starts_from_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");

    Settings::update(&path, |settings| settings.packages.show_aur = true).unwrap();

    let mut wanted = Settings::default();
    wanted.packages.show_aur = true;
    assert_eq!(Settings::load(&path).settings, wanted);
}

#[test]
fn an_update_refuses_a_file_it_cannot_understand_and_leaves_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    fs::write(&path, "[general\n").unwrap();

    let refused = Settings::update(&path, |settings| settings.packages.show_aur = true);

    assert!(
        matches!(refused, Err(SettingsError::Parse { path: _, source: _ })),
        "{refused:?}"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "[general\n");
}

#[test]
fn an_update_waits_for_the_lock_another_writer_holds() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let held = fs::File::create(dir.path().join("settings.toml.lock")).unwrap();
    held.lock().unwrap();

    let writer = {
        let path = path.clone();
        std::thread::Builder::new()
            .name("update".to_owned())
            .spawn(move || Settings::update(&path, |settings| settings.packages.show_aur = true))
            .unwrap()
    };

    std::thread::sleep(Duration::from_millis(100));
    assert!(!path.exists());

    drop(held);
    writer.join().unwrap().unwrap();
    assert!(Settings::load(&path).settings.packages.show_aur);
}

use core::time::Duration;
use std::path::Path;
use std::time::Instant;

use toolbox_config::{Autostart, RefreshInterval, SettingChange, Settings};

use super::{FileStore, SettingsStore as _};
use crate::testing::PATIENCE;

const FORTY_FIVE: SettingChange = SettingChange::Refresh(RefreshInterval::Minutes(45));

fn eventually(done: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        if done() {
            return true;
        }

        std::thread::sleep(Duration::from_millis(5));
    }

    false
}

fn store(dir: &Path) -> (FileStore, Autostart) {
    let autostart = Autostart::new(dir.join("autostart"), dir.join("autostart.desktop"));
    (
        FileStore::new(dir.join("settings.toml"), autostart.clone()),
        autostart,
    )
}

fn changed(change: &SettingChange) -> Settings {
    let mut settings = Settings::default();
    change.apply(&mut settings);
    settings
}

#[test]
fn a_change_reaches_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = store(dir.path());

    store.save(FORTY_FIVE);

    let path = dir.path().join("settings.toml");
    assert!(eventually(
        || Settings::load(&path).settings == changed(&FORTY_FIVE)
    ));
}

#[test]
fn start_at_login_sets_and_takes_back_the_link() {
    let dir = tempfile::tempdir().unwrap();
    let (store, autostart) = store(dir.path());

    store.set_autostart(true);
    assert!(eventually(|| autostart.is_enabled()));

    store.set_autostart(false);
    assert!(eventually(|| !autostart.is_enabled()));
}

#[test]
fn a_change_is_written_before_the_store_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let (store, autostart) = store(dir.path());

    store.save(FORTY_FIVE);
    store.set_autostart(true);
    drop(store);

    assert_eq!(
        Settings::load(&dir.path().join("settings.toml")).settings,
        changed(&FORTY_FIVE)
    );
    assert!(autostart.is_enabled());
}

#[test]
fn a_change_keeps_a_key_the_command_line_wrote_meanwhile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let (store, _) = store(dir.path());
    changed(&SettingChange::Aur(true)).save(&path).unwrap();

    store.save(FORTY_FIVE);
    drop(store);

    let saved = Settings::load(&path).settings;
    assert_eq!(saved.status.refresh, RefreshInterval::Minutes(45));
    assert!(saved.packages.show_aur);
}

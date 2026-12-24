use core::sync::atomic::AtomicBool;
use core::time::Duration;
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Instant;

use egui::Context;
use toolbox_config::{Autostart, Minutes, RefreshInterval, SettingChange, Settings};
use toolbox_gui_kit::toasts::{self, Toasts};
use toolbox_plan::Toggle;

use super::{FileStore, SettingsStore as _};
use crate::testing::PATIENCE;
use crate::window_state::{self, WindowState};

fn forty_five() -> SettingChange {
    SettingChange::Refresh(RefreshInterval::Every(Minutes::new(45).unwrap()))
}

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
        FileStore::new(
            dir.join("settings.toml"),
            Some(dir.join("state.json")),
            autostart.clone(),
            Context::default(),
        ),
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

    store.save(forty_five());

    let path = dir.path().join("settings.toml");
    assert!(eventually(
        || Settings::load(&path).settings == changed(&forty_five())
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

    store.save(forty_five());
    store.set_autostart(true);
    drop(store);

    assert_eq!(
        Settings::load(&dir.path().join("settings.toml")).settings,
        changed(&forty_five())
    );
    assert!(autostart.is_enabled());
}

#[test]
fn a_change_keeps_a_key_the_command_line_wrote_meanwhile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let (store, _) = store(dir.path());
    Settings::update(&path, |settings| {
        SettingChange::Aur(Toggle::On).apply(settings);
    })
    .unwrap();

    store.save(forty_five());
    drop(store);

    let saved = Settings::load(&path).settings;
    assert_eq!(
        saved.status.refresh(),
        RefreshInterval::Every(Minutes::new(45).unwrap())
    );
    assert!(saved.packages.show_aur);
}

#[test]
fn the_note_of_an_unsaved_setting_names_the_cause() {
    let texts = notes_of(
        |blocker| (blocker.join("settings.toml"), None),
        |store| {
            store.save(forty_five());
        },
    );

    assert!(
        texts.len() == 1 && texts[0].contains("file/settings.toml"),
        "{texts:?}"
    );
}

#[test]
fn a_state_that_cannot_be_kept_is_told_once() {
    let texts = notes_of(
        |blocker| {
            (
                blocker.with_file_name("settings.toml"),
                Some(blocker.join("state.json")),
            )
        },
        |store| {
            store.keep_state(WindowState::default());
            store.keep_state(WindowState::default());
        },
    );

    assert!(
        texts.len() == 1 && texts[0].contains("file/state.json"),
        "{texts:?}"
    );
}

/// The thread never started or panicked, so nothing takes the changes.
#[test]
fn a_lost_settings_thread_is_told_once() {
    let texts = notes_raised(|ctx| {
        let store = FileStore {
            jobs: Some(channel().0),
            worker: None,
            ctx,
            loss_told: AtomicBool::default(),
        };

        store.save(forty_five());
        store.set_autostart(true);
    });

    assert!(
        texts.len() == 1 && texts[0].starts_with("Settings can no longer be saved"),
        "{texts:?}"
    );
}

/// The notes a store raises when its files sit below a plain file, which
/// no folder can be made in.
fn notes_of(
    paths: impl FnOnce(&Path) -> (std::path::PathBuf, Option<std::path::PathBuf>),
    work: impl FnOnce(&FileStore),
) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("file");
    std::fs::write(&blocker, "").unwrap();

    let autostart = Autostart::new(dir.path().join("autostart"), dir.path().join("a.desktop"));
    let (path, state) = paths(&blocker);

    notes_raised(|ctx| {
        let store = FileStore::new(path, state, autostart, ctx);
        work(&store);
    })
}

fn notes_raised(work: impl FnOnce(Context)) -> Vec<String> {
    let mut harness = toolbox_gui_kit::testing::harness(600.0, 300.0).build_ui_state(
        |ui, toasts: &mut Toasts| {
            toasts.show(ui.ctx(), ui.max_rect(), toasts::Texts { name: "Note" });
        },
        Toasts::default(),
    );

    work(harness.ctx.clone());
    harness.step();

    harness
        .state()
        .texts()
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// The window's state is replaced whole, so a crash leaves the old file
/// or the new one, and no temporary file stays behind.
#[test]
fn the_state_is_written_whole_and_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = store(dir.path());
    let state = WindowState {
        sidebar_expanded: false,
        ..WindowState::default()
    };

    store.keep_state(state.clone());
    drop(store);

    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();

    assert_eq!(names, ["state.json"]);
    assert_eq!(
        window_state::read(&dir.path().join("state.json")),
        Some(state)
    );
}

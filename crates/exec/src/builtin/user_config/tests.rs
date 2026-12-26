use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;
use std::{fs, io};

use toolbox_fs::testing::as_person;
use toolbox_plan::procedure::Builtin;
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_plan::{ConfigWord, HomePath, MAX_CONFIG_BYTES, StepId, Toggle, UserConfigEdit};

use super::edit_user_config;
use crate::builtin::{FileChange, execute};
use crate::test_support::{assert_failed, mode, printed};

/// The `kwinrc` that `kwriteconfig6` wrote with the switch on in Lima.
const KWRITECONFIG_KWINRC: &str = toolbox_plan::testing::user_config::KWINRC;

/// The `kwinrc` of a used Plasma session on a Garuda install, with the
/// switch on.
const SESSION_KWINRC: &str = toolbox_plan::testing::user_config::INSTALLED_KWINRC;

/// Discord's `settings.json` of the same install.
const DISCORD: &str = toolbox_plan::testing::user_config::INSTALLED_DISCORD_SETTINGS_JSON;

fn word(value: &str) -> ConfigWord {
    ConfigWord::new(value).unwrap()
}

fn audio() -> UserConfigEdit {
    UserConfigEdit::File {
        path: HomePath::new(".config/wireplumber/wireplumber.conf.d/disable-suspension.conf")
            .unwrap(),
        content: "monitor.alsa.rules = []\n".parse().unwrap(),
    }
}

fn kwin() -> UserConfigEdit {
    UserConfigEdit::IniKey {
        path: HomePath::new(".config/kwinrc").unwrap(),
        group: word("Windows"),
        key: word("BorderlessMaximizedWindows"),
        on: word("true"),
        off: word("false"),
    }
}

fn discord() -> UserConfigEdit {
    UserConfigEdit::JsonFlag {
        path: HomePath::new(".config/discord/settings.json").unwrap(),
        key: word("SKIP_HOST_UPDATE"),
    }
}

fn read(home: &Path, path: &str) -> String {
    fs::read_to_string(home.join(path)).unwrap()
}

#[test]
fn a_file_is_created_with_its_folders_and_removed_again() {
    let home = tempfile::tempdir().unwrap();
    let path = ".config/wireplumber/wireplumber.conf.d/disable-suspension.conf";

    assert_eq!(
        edit_user_config(home.path(), &audio(), Toggle::On).unwrap(),
        FileChange::Written
    );
    assert_eq!(read(home.path(), path), "monitor.alsa.rules = []\n");
    assert_eq!(
        edit_user_config(home.path(), &audio(), Toggle::On).unwrap(),
        FileChange::Unchanged
    );
    assert_eq!(
        edit_user_config(home.path(), &audio(), Toggle::Off).unwrap(),
        FileChange::Removed
    );
    assert!(!home.path().join(path).exists());
    assert_eq!(
        edit_user_config(home.path(), &audio(), Toggle::Off).unwrap(),
        FileChange::Unchanged
    );
}

fn session_kwinrc_off() -> String {
    let off = SESSION_KWINRC.replace(
        "BorderlessMaximizedWindows=true\n",
        "BorderlessMaximizedWindows=false\n",
    );

    assert_ne!(off, SESSION_KWINRC);
    off
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_fresh_kwinrc_is_what_kwriteconfig_writes() {
    let home = tempfile::tempdir().unwrap();

    edit_user_config(home.path(), &kwin(), Toggle::On).unwrap();

    assert_eq!(read(home.path(), ".config/kwinrc"), KWRITECONFIG_KWINRC);
}

#[test]
fn an_existing_kwinrc_keeps_everything_else_and_its_mode() {
    let home = tempfile::tempdir().unwrap();
    let kwinrc = home.path().join(".config/kwinrc");

    fs::create_dir_all(kwinrc.parent().unwrap()).unwrap();
    fs::write(&kwinrc, SESSION_KWINRC).unwrap();
    fs::set_permissions(&kwinrc, fs::Permissions::from_mode(0o600)).unwrap();

    assert_eq!(
        edit_user_config(home.path(), &kwin(), Toggle::On).unwrap(),
        FileChange::Unchanged
    );

    edit_user_config(home.path(), &kwin(), Toggle::Off).unwrap();

    assert_eq!(read(home.path(), ".config/kwinrc"), session_kwinrc_off());
    assert_eq!(mode(&kwinrc), 0o600);

    edit_user_config(home.path(), &kwin(), Toggle::On).unwrap();

    assert_eq!(read(home.path(), ".config/kwinrc"), SESSION_KWINRC);
}

#[test]
fn discord_keeps_its_other_settings() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join(".config/discord/settings.json");

    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, DISCORD).unwrap();

    edit_user_config(home.path(), &discord(), Toggle::On).unwrap();

    let mut wanted = json(DISCORD);
    wanted["SKIP_HOST_UPDATE"] = serde_json::Value::Bool(true);

    assert_eq!(
        json(&read(home.path(), ".config/discord/settings.json")),
        wanted
    );

    edit_user_config(home.path(), &discord(), Toggle::Off).unwrap();

    assert_eq!(
        json(&read(home.path(), ".config/discord/settings.json")),
        json(DISCORD)
    );
}

/// Edit: the captured settings padded with spaces past the cap, still
/// valid JSON.
#[test]
fn a_file_past_the_cap_is_left_alone_and_fails() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join(".config/discord/settings.json");
    let padded = format!("{DISCORD}{}", " ".repeat(MAX_CONFIG_BYTES));

    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, &padded).unwrap();

    let error = edit_user_config(home.path(), &discord(), Toggle::On).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::FileTooLarge, "{error}");
    assert_eq!(read(home.path(), ".config/discord/settings.json"), padded);
}

/// Edit: the file cut after its first key, as a crash in the middle of a
/// write leaves it.
#[test]
fn invalid_json_is_left_alone_and_fails() {
    let home = tempfile::tempdir().unwrap();
    let settings = home.path().join(".config/discord/settings.json");
    let cut = DISCORD.split_once("true").unwrap().0;

    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, cut).unwrap();

    let error = edit_user_config(home.path(), &discord(), Toggle::On).unwrap_err();

    assert!(error.to_string().contains("not valid JSON"), "{error}");
    assert_eq!(read(home.path(), ".config/discord/settings.json"), cut);
}

#[test]
fn a_symlinked_file_stays_a_link_and_its_target_changes() {
    let home = tempfile::tempdir().unwrap();
    let dotfiles = home.path().join("dotfiles");
    let kwinrc = home.path().join(".config/kwinrc");

    fs::create_dir_all(&dotfiles).unwrap();
    fs::create_dir_all(kwinrc.parent().unwrap()).unwrap();
    fs::write(dotfiles.join("kwinrc"), session_kwinrc_off()).unwrap();
    symlink(dotfiles.join("kwinrc"), &kwinrc).unwrap();

    edit_user_config(home.path(), &kwin(), Toggle::On).unwrap();

    assert!(
        fs::symlink_metadata(&kwinrc)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        fs::read_to_string(dotfiles.join("kwinrc")).unwrap(),
        SESSION_KWINRC
    );
}

#[test]
fn the_step_names_the_file_and_fails_without_a_home() {
    let home = tempfile::tempdir().unwrap();
    let builtin = Builtin::EditUserConfig {
        edit: kwin(),
        on: Toggle::On,
    };

    let mut events = Vec::new();

    assert_eq!(
        execute(
            Path::new("/"),
            Some(home.path()),
            StepId::new(1),
            &builtin,
            &mut events
        ),
        Outcome::Succeeded
    );
    assert_eq!(
        events,
        [Event::Output {
            step: StepId::new(1),
            data: "wrote ~/.config/kwinrc\r\n".to_owned()
        }]
    );

    assert_failed(execute(
        Path::new("/"),
        None,
        StepId::new(2),
        &builtin,
        &mut Vec::new(),
    ));
}

#[test]
fn a_file_in_the_way_of_the_target_is_an_error() {
    let home = tempfile::tempdir().unwrap();

    fs::write(home.path().join(".config"), "").unwrap();

    edit_user_config(home.path(), &audio(), Toggle::On).unwrap_err();
}

#[test]
fn a_folder_is_no_ini_file() {
    let home = tempfile::tempdir().unwrap();

    fs::create_dir_all(home.path().join(".config/kwinrc")).unwrap();

    edit_user_config(home.path(), &kwin(), Toggle::On).unwrap_err();
}

#[test]
fn a_write_failure_keeps_no_temporary_file() {
    let home = tempfile::tempdir().unwrap();

    fs::set_permissions(home.path(), fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(home.path().join(".config")).unwrap();
    fs::write(home.path().join(".config/kwinrc"), session_kwinrc_off()).unwrap();
    fs::set_permissions(
        home.path().join(".config"),
        fs::Permissions::from_mode(0o555),
    )
    .unwrap();

    as_person(|| edit_user_config(home.path(), &kwin(), Toggle::On)).unwrap_err();

    let left: Vec<_> = fs::read_dir(home.path().join(".config"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();

    assert_eq!(left.len(), 1, "no temporary file is left: {left:?}");

    fs::set_permissions(
        home.path().join(".config"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
}

/// A folder that may be written but not read takes the file and refuses
/// the sync, as an I/O error on the folder does.
#[test]
fn a_folder_that_cannot_be_synced_is_named_beside_the_changed_file() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join(".config");
    fs::set_permissions(home.path(), fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("kwinrc"), session_kwinrc_off()).unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o300)).unwrap();

    let builtin = Builtin::EditUserConfig {
        edit: kwin(),
        on: Toggle::On,
    };

    let mut events = Vec::new();

    let outcome = as_person(|| {
        execute(
            Path::new("/"),
            Some(home.path()),
            StepId::new(1),
            &builtin,
            &mut events,
        )
    });

    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();

    assert_failed(outcome);
    assert_eq!(read(home.path(), ".config/kwinrc"), SESSION_KWINRC);
    let said = printed(&events);
    assert!(
        said.starts_with("~/.config/kwinrc is changed, but may not survive a power loss"),
        "{said}"
    );
}

#[test]
fn switching_a_linked_file_off_and_on_never_touches_its_target() {
    let home = tempfile::tempdir().unwrap();
    let path = ".config/wireplumber/wireplumber.conf.d/disable-suspension.conf";
    let link = home.path().join(path);
    let target = home.path().join("dotfiles.conf");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    fs::write(&target, "mine\n").unwrap();
    symlink(&target, &link).unwrap();

    assert_eq!(
        edit_user_config(home.path(), &audio(), Toggle::Off).unwrap(),
        FileChange::Removed
    );
    fs::symlink_metadata(&link).unwrap_err();
    assert_eq!(fs::read_to_string(&target).unwrap(), "mine\n");

    assert_eq!(
        edit_user_config(home.path(), &audio(), Toggle::On).unwrap(),
        FileChange::Written
    );
    assert!(fs::symlink_metadata(&link).unwrap().is_file());
    assert_eq!(read(home.path(), path), "monitor.alsa.rules = []\n");
    assert_eq!(fs::read_to_string(&target).unwrap(), "mine\n");
}

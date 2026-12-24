use std::fs;

use super::Autostart;

fn setup() -> (tempfile::TempDir, Autostart) {
    let dir = tempfile::tempdir().unwrap();
    let desktop_file = dir.path().join("share/autostart.desktop");
    fs::create_dir_all(desktop_file.parent().unwrap()).unwrap();
    fs::write(&desktop_file, "[Desktop Entry]\n").unwrap();
    let autostart = Autostart::new(dir.path().join("config/autostart"), desktop_file);
    (dir, autostart)
}

#[test]
fn starts_disabled_without_a_link() {
    let (_dir, autostart) = setup();

    assert!(!autostart.is_enabled());
}

#[test]
fn enabling_links_the_installed_desktop_file() {
    let (dir, autostart) = setup();

    autostart.enable().unwrap();

    assert!(autostart.is_enabled());
    let link = dir.path().join("config/autostart/garuda-toolbox.desktop");

    assert_eq!(
        fs::read_link(link).unwrap(),
        dir.path().join("share/autostart.desktop")
    );
}

#[test]
fn enabling_twice_replaces_the_old_link() {
    let (dir, autostart) = setup();

    autostart.enable().unwrap();
    autostart.enable().unwrap();

    let link = dir.path().join("config/autostart/garuda-toolbox.desktop");
    assert_eq!(
        fs::read_link(link).unwrap(),
        dir.path().join("share/autostart.desktop")
    );
}

#[test]
fn disabling_removes_only_the_link() {
    let (dir, autostart) = setup();
    let folder = dir.path().join("config/autostart");
    autostart.enable().unwrap();
    fs::write(folder.join("other.desktop"), "").unwrap();

    autostart.disable().unwrap();

    assert!(!autostart.is_enabled());
    assert!(folder.join("other.desktop").exists());
}

#[test]
fn disabling_without_a_link_is_fine() {
    let (_dir, autostart) = setup();

    autostart.disable().unwrap();
}

#[test]
fn a_dangling_link_still_counts_as_enabled() {
    let (dir, autostart) = setup();
    autostart.enable().unwrap();
    fs::remove_file(dir.path().join("share/autostart.desktop")).unwrap();

    assert!(autostart.is_enabled());
    assert!(
        !dir.path()
            .join("config/autostart/garuda-toolbox.desktop")
            .exists()
    );
}

#[test]
fn following_moves_turns_nothing_on() {
    let (_dir, autostart) = setup();

    autostart.follow_moves().unwrap();

    assert!(!autostart.is_enabled());
}

/// setup-assistant links the menu entry when it hands over to the app.
#[test]
fn the_link_setup_assistant_hands_over_moves_to_the_autostart_entry() {
    let (dir, autostart) = setup();
    let folder = dir.path().join("config/autostart");
    fs::create_dir_all(&folder).unwrap();
    let link = folder.join("garuda-toolbox.desktop");
    std::os::unix::fs::symlink("/usr/share/applications/garuda-toolbox.desktop", &link).unwrap();

    autostart.follow_moves().unwrap();

    assert_eq!(
        fs::read_link(link).unwrap(),
        dir.path().join("share/autostart.desktop")
    );
}

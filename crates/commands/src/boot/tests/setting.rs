use toolbox_cli::Exit;
use toolbox_cli::args::BootKey;

use super::super::set;
use super::{grub, read, setting};

#[test]
fn a_default_entry_the_menu_lists_is_planned() {
    let plan = set(&setting(BootKey::Default, "uefi-firmware"), &grub(), read()).unwrap();
    let text = format!("{:?}", plan.steps());

    assert!(text.contains("Entry(\"uefi-firmware\")"), "{text}");
}

/// The page offers the entries of the menu only, so an id it does not list
/// is unknown, with the closest one as a hint.
#[test]
fn a_default_entry_the_menu_lacks_is_refused_as_unknown() {
    let refused = set(&setting(BootKey::Default, "uefi-firmwar"), &grub(), read()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
    assert!(
        refused.message().contains("no entry `uefi-firmwar`"),
        "{refused:?}"
    );
    assert!(refused.message().contains("`uefi-firmware`"), "{refused:?}");

    for unlisted in ["nosuch-entry", "saved", "0"] {
        let unknown = set(&setting(BootKey::Default, unlisted), &grub(), read()).unwrap_err();
        assert_eq!(unknown.exit(), Exit::Unavailable, "{unlisted}");
    }
}

#[test]
fn a_default_entry_without_a_menu_read_is_not_available() {
    let refused = set(&setting(BootKey::Default, "uefi-firmware"), &grub(), || {
        None
    })
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
    assert!(
        refused.message().contains("could not be read"),
        "{refused:?}"
    );
}

#[test]
fn a_background_that_does_not_exist_is_refused_as_unknown() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("nonexistent.png");

    let refused = set(
        &setting(BootKey::Background, missing.to_str().unwrap()),
        &grub(),
        read(),
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
    assert!(
        refused.message().contains("there is no file"),
        "{refused:?}"
    );

    let present = folder.path().join("garuda.png");
    std::fs::write(&present, b"").unwrap();
    set(
        &setting(BootKey::Background, present.to_str().unwrap()),
        &grub(),
        read(),
    )
    .unwrap();
}

#[test]
fn a_theme_that_does_not_exist_is_refused_as_unknown() {
    let folder = tempfile::tempdir().unwrap();
    let theme = folder.path().join("theme.txt");

    let refused = set(
        &setting(BootKey::Theme, theme.to_str().unwrap()),
        &grub(),
        read(),
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
    assert!(
        refused.message().contains("there is no file"),
        "{refused:?}"
    );

    std::fs::write(&theme, b"").unwrap();
    set(
        &setting(BootKey::Theme, theme.to_str().unwrap()),
        &grub(),
        read(),
    )
    .unwrap();
    set(&setting(BootKey::Theme, "none"), &grub(), read()).unwrap();
}

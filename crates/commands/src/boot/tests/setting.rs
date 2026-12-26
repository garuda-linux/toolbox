use toolbox_cli::Exit;
use toolbox_cli::args::BootKey;
use toolbox_plan::GrubState;
use toolbox_state::boot::CurrentGrub;

use super::super::set;
use super::{grub, read, setting};

#[test]
fn a_default_entry_the_menu_lists_is_planned() {
    let plan = set(&setting(BootKey::Default, "uefi-firmware"), &grub(), read())
        .unwrap()
        .plan();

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
    drop(
        set(
            &setting(BootKey::Background, present.to_str().unwrap()),
            &grub(),
            read(),
        )
        .unwrap(),
    );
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
    drop(
        set(
            &setting(BootKey::Theme, theme.to_str().unwrap()),
            &grub(),
            read(),
        )
        .unwrap(),
    );
    drop(set(&setting(BootKey::Theme, "none"), &grub(), read()).unwrap());
}

/// boot-options.md: with remember on, **Default entry** cannot be changed.
#[test]
fn a_default_entry_while_remember_is_on_hints_at_switching_it_off() {
    let mut system = grub();
    let remembers = super::DEFAULTS.replace(
        "GRUB_DEFAULT=0",
        "GRUB_DEFAULT=saved\nGRUB_SAVEDEFAULT=true",
    );

    system.insert(CurrentGrub(GrubState::read(&remembers)));

    let refused = set(&setting(BootKey::Default, "uefi-firmware"), &system, read()).unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert!(
        refused.message().contains("`boot set remember off`"),
        "{refused:?}"
    );
}

#[test]
fn a_command_line_with_a_variable_is_refused_before_the_run() {
    let mut system = grub();
    let custom: String = super::DEFAULTS
        .lines()
        .map(|line| match line.split_once('=') {
            Some(("GRUB_CMDLINE_LINUX_DEFAULT", _)) => {
                "GRUB_CMDLINE_LINUX_DEFAULT=\"quiet $EXTRA\"\n".to_owned()
            }
            _ => format!("{line}\n"),
        })
        .collect();

    system.insert(CurrentGrub(GrubState::read(&custom)));

    let refused = set(&setting(BootKey::Quiet, "off"), &system, read()).unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert!(
        refused.message().contains("a second line with +=")
            && refused.message().contains("edit /etc/default/grub instead"),
        "{refused:?}"
    );
}

/// A value that is no number or switch, or out of range, is a usage error
/// as in `settings set`.
#[test]
fn a_value_that_cannot_be_parsed_is_a_usage_error() {
    let cases = [
        (BootKey::Timeout, "abc"),
        (BootKey::Timeout, "301"),
        (BootKey::Timeout, "1.5"),
        (BootKey::Timeout, " 5"),
        (BootKey::Quiet, "ON"),
        (BootKey::Quiet, "yes"),
        (BootKey::Quiet, "1"),
        (BootKey::Background, "../../etc/passwd"),
        (BootKey::Theme, "/boot/\"x\".txt"),
        (BootKey::Plymouth, "../../etc"),
    ];

    for (key, value) in cases {
        let refused = set(&setting(key, value), &grub(), read()).unwrap_err();

        assert_eq!(refused.exit(), Exit::Usage, "{key:?} {value}");
    }
}

#[test]
fn a_plymouth_theme_that_is_not_installed_is_unknown() {
    let refused = set(&setting(BootKey::Plymouth, "nosuchtheme"), &grub(), read()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable, "{refused:?}");
}

#[test]
fn a_timeout_the_menu_has_already_says_why_there_is_nothing_to_do() {
    let refused = set(&setting(BootKey::Timeout, "5"), &grub(), read()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Success);
    assert_eq!(
        refused.message(),
        "Nothing to do: the menu waits 5 seconds already."
    );
}

#[test]
fn a_plymouth_theme_the_rule_refuses_is_a_usage_error() {
    let refused = set(&setting(BootKey::Plymouth, "no way"), &grub(), read()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Usage);
    assert!(refused.message().contains("no way"), "{refused:?}");
}

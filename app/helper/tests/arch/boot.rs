//! The Boot options page's root actions in the Arch test image, against
//! a fixture `/etc/default/grub` (the image has no GRUB, so the file is
//! put there and removed again). It has neither `grub-mkconfig` nor
//! `plymouth-set-default-theme` either, so the tests check that their
//! steps fail without touching anything.

use core::error::Error;
use std::fs;
use std::path::Path;

use toolbox_plan::protocol::Outcome;
use toolbox_plan::testing::grub::adds;
use toolbox_plan::{
    DefaultEntry, GrubMenu, GrubPicture, GrubSetting, GrubSettings, GrubTimeout, MenuEntryId,
    PlymouthTheme, RootAction,
};

use super::common::TestResult;
use super::{apply, failed, restore, saved};

const DEFAULTS: &str = "/etc/default/grub";
const BACKUP: &str = "/etc/default/grub.bak";
const MENU: &str = "/boot/grub/grub.cfg";
const MKCONFIG: &str = "/usr/bin/grub-mkconfig";
const SET_THEME: &str = "/usr/bin/plymouth-set-default-theme";

const FIXTURE: &str = "\
# GRUB boot loader configuration

GRUB_DEFAULT=0
GRUB_TIMEOUT=5
GRUB_DISTRIBUTOR=\"Arch\"
GRUB_CMDLINE_LINUX_DEFAULT=\"loglevel=3 quiet\"
GRUB_CMDLINE_LINUX=\"\"

# Uncomment one of them for the gfx desired, a image background or a gfxtheme
#GRUB_BACKGROUND=\"/path/to/wallpaper\"
#GRUB_THEME=\"/path/to/gfxtheme\"

# Uncomment to make GRUB remember the last selection.
#GRUB_SAVEDEFAULT=true
GRUB_DISABLE_SUBMENU=y
GRUB_DISABLE_SUBMENU=n # the last one counts
";

const EDITED: &str = "\
# GRUB boot loader configuration

GRUB_DEFAULT=\"gnulinux-advanced-1>gnulinux-linux-lts-1\"
GRUB_TIMEOUT=12
GRUB_DISTRIBUTOR=\"Arch\"
GRUB_CMDLINE_LINUX_DEFAULT=\"loglevel=3 quiet splash mitigations=off\"
GRUB_CMDLINE_LINUX=\"\"

# Uncomment one of them for the gfx desired, a image background or a gfxtheme
GRUB_BACKGROUND=\"/usr/share/toolbox-test/back-1+2.png\"
#GRUB_THEME=\"/path/to/gfxtheme\"

# Uncomment to make GRUB remember the last selection.
GRUB_SAVEDEFAULT=true
GRUB_DISABLE_SUBMENU=y
GRUB_DISABLE_SUBMENU=y # the last one counts
GRUB_DISABLE_OS_PROBER=false
";

fn settings() -> Result<GrubSettings, Box<dyn Error>> {
    Ok(GrubSettings::new(vec![
        GrubSetting::Default(DefaultEntry::Entry(MenuEntryId::new(
            "gnulinux-advanced-1>gnulinux-linux-lts-1",
        )?)),
        GrubSetting::Timeout(GrubTimeout::new(12)?),
        GrubSetting::KernelParameters(adds("loglevel=3 quiet splash mitigations=off")),
        GrubSetting::Submenus(toolbox_plan::Toggle::Off),
        GrubSetting::SaveDefault(toolbox_plan::Toggle::On),
        GrubSetting::OsProber(toolbox_plan::Toggle::On),
        GrubSetting::Background(Some(GrubPicture::new(
            "/usr/share/toolbox-test/back-1+2.png",
        )?)),
    ])?)
}

/// The typed edit as root on the real `/etc`: only the wanted values
/// change, the old file stays beside it, a repeat writes nothing.
#[test]
#[ignore = "needs the Arch container"]
fn grub_settings_change_only_their_lines_of_the_real_file() -> TestResult {
    let (defaults, backup) = (saved(DEFAULTS)?, saved(BACKUP)?);

    fs::create_dir_all("/etc/default")?;
    fs::write(DEFAULTS, FIXTURE)?;

    let first = apply(vec![RootAction::SetGrubSettings {
        settings: settings()?,
    }])?;

    let written = fs::read_to_string(DEFAULTS)?;
    let kept = fs::read_to_string(BACKUP)?;
    let second = apply(vec![RootAction::SetGrubSettings {
        settings: settings()?,
    }])?;

    let sourced = std::process::Command::new("/usr/bin/sh")
        .args([
            "-c",
            ". /etc/default/grub && printf '%s|%s|%s' \"$GRUB_DEFAULT\" \"$GRUB_BACKGROUND\" \"$GRUB_CMDLINE_LINUX_DEFAULT\"",
        ])
        .output()?;

    restore(DEFAULTS, defaults.as_deref())?;
    restore(BACKUP, backup.as_deref())?;

    assert_eq!(first, [Outcome::Succeeded]);
    assert_eq!(written, EDITED);
    assert_eq!(kept, FIXTURE);
    assert_eq!(second, [Outcome::Skipped], "already as wanted");

    assert_eq!(
        String::from_utf8_lossy(&sourced.stdout),
        "gnulinux-advanced-1>gnulinux-linux-lts-1|/usr/share/toolbox-test/back-1+2.png|loglevel=3 quiet splash mitigations=off"
    );
    Ok(())
}

/// Without `/etc/default/grub` GRUB is not the boot loader: the step
/// fails and the file is not created.
#[test]
#[ignore = "needs the Arch container"]
fn grub_settings_fail_without_the_file_and_create_nothing() -> TestResult {
    assert!(
        !Path::new(DEFAULTS).exists(),
        "the image has {DEFAULTS} now, this test needs one without"
    );

    let outcomes = apply(vec![
        RootAction::SetGrubSettings {
            settings: settings()?,
        },
        RootAction::GenerateGrubConfig,
    ])?;

    assert!(
        failed(&outcomes),
        "the plan must stop before grub-mkconfig: {outcomes:?}"
    );
    assert!(!Path::new(DEFAULTS).exists());
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn generating_the_menu_needs_grub() -> TestResult {
    assert!(
        !Path::new(MKCONFIG).exists(),
        "the image has GRUB now, this test needs one without"
    );

    let outcomes = apply(vec![RootAction::GenerateGrubConfig])?;

    assert!(failed(&outcomes), "{outcomes:?}");
    assert!(!Path::new(MENU).exists(), "a menu appeared without GRUB");
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn the_plymouth_theme_needs_plymouth() -> TestResult {
    assert!(
        !Path::new(SET_THEME).exists(),
        "the image has Plymouth now, this test needs one without"
    );

    let outcomes = apply(vec![RootAction::SetPlymouthTheme {
        theme: PlymouthTheme::new("bgrt")?,
    }])?;

    assert!(failed(&outcomes), "{outcomes:?}");
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn the_menu_read_answers_titles_and_ids_only() -> TestResult {
    assert!(
        !Path::new(MENU).exists(),
        "the image has a GRUB menu now, this test would write over it"
    );

    let made_folder = !Path::new("/boot/grub").exists();

    fs::create_dir_all("/boot/grub")?;
    fs::write(
        MENU,
        "password_pbkdf2 admin grub.pbkdf2.sha512.10000.ABCDEF\n\
         menuentry 'Arch Linux' $menuentry_id_option 'gnulinux-simple-1' {\n\
         \tlinux /vmlinuz-linux root=UUID=1 rw\n}\n",
    )?;

    let output = crate::oneshot::output(&["read", "grub-menu"])?;

    fs::remove_file(MENU)?;

    if made_folder {
        fs::remove_dir("/boot/grub")?;
    }

    let line = String::from_utf8(output.stdout)?;
    let menu = GrubMenu::parse(line.trim_end())?;

    assert!(output.status.success());
    assert_eq!(menu.entries.len(), 1);
    assert_eq!(
        menu.entries.first().map(|entry| entry.id.as_str()),
        Some("gnulinux-simple-1")
    );
    assert!(
        !line.contains("pbkdf2") && !line.contains("vmlinuz"),
        "{line}"
    );
    Ok(())
}

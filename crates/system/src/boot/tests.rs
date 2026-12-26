mod menu;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use tempfile::TempDir;
use toolbox_plan::{DefaultEntry, MenuEntryId, PlymouthTheme};
use toolbox_state::boot::{Machine, PlymouthState};

use super::{BootSource as _, SystemBoot};
use crate::ProbeError;
use crate::test_support::{fake_program, write};

const DEFAULT_GRUB: &str = toolbox_plan::testing::grub::INSTALLED_DEFAULT_GRUB;

const PLYMOUTHD_CONF: &str = include_str!("fixtures/plymouthd.conf");
const PLYMOUTHD_DEFAULTS: &str = include_str!("fixtures/plymouthd.defaults");
/// `ls -1 ./*/` in the VM's theme folder.
const THEME_FILES: &str = include_str!("fixtures/plymouth-theme-files");

const DETECT_VIRT: &str = include_str!("fixtures/detect-virt.stdout");
/// The laptop answered `none` and exited with 1.
const BARE_METAL: &str = include_str!("fixtures/bare-metal/detect-virt");

fn theme(name: &str) -> PlymouthTheme {
    PlymouthTheme::new(name).unwrap()
}

/// The VM's theme folder: every listed file, empty, as only the names
/// count.
fn install_themes(root: &Path) {
    let themes = root.join("usr/share/plymouth/themes");
    let mut folder = themes.clone();

    for line in THEME_FILES.lines().filter(|line| !line.is_empty()) {
        if let Some(name) = line
            .strip_prefix("./")
            .and_then(|line| line.strip_suffix("/:"))
        {
            folder = themes.join(name);
            fs::create_dir_all(&folder).unwrap();
        } else {
            fs::write(folder.join(line), "").unwrap();
        }
    }
}

fn plymouth_system() -> TempDir {
    let root = tempfile::tempdir().unwrap();

    install_themes(root.path());
    write(root.path(), "etc/plymouth/plymouthd.conf", PLYMOUTHD_CONF);
    write(
        root.path(),
        "usr/share/plymouth/plymouthd.defaults",
        PLYMOUTHD_DEFAULTS,
    );
    root
}

#[test]
fn the_grub_file_is_read_into_its_state() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "etc/default/grub", DEFAULT_GRUB);

    let state = SystemBoot::new(root.path(), "/nonexistent")
        .grub()
        .unwrap()
        .0;

    assert_eq!(
        state.default,
        Ok(DefaultEntry::Entry(MenuEntryId::new("0").unwrap()))
    );
    assert_eq!(state.timeout, toolbox_plan::GrubTimeout::new(5).ok());
    assert_eq!(
        state
            .kernel_parameters
            .map(|parameters| parameters.to_string()),
        Ok("quiet loglevel=3".to_owned())
    );
}

#[test]
fn a_system_without_the_grub_file_has_no_grub() {
    let root = tempfile::tempdir().unwrap();

    assert_eq!(
        SystemBoot::new(root.path(), "/nonexistent").grub(),
        Err(ProbeError::Unavailable)
    );
}

/// GRUB is installed and wrote a menu, so the file belongs there. After a
/// start by systemd-boot the menu is only left over.
#[test]
fn a_lost_grub_file_is_a_failure_where_grub_boots() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "usr/bin/grub-mkconfig", "");
    write(root.path(), "boot/grub/grub.cfg", "");
    let boot = SystemBoot::new(root.path(), "/nonexistent");

    let error = boot.grub().unwrap_err();
    assert!(error.is_failure(), "{error}");
    assert!(error.to_string().contains("/etc/default/grub"), "{error}");

    write(root.path(), "etc/kernel/install.conf", "layout=uki\n");
    assert_eq!(boot.grub(), Err(ProbeError::Unavailable));
}

/// Links that lead to themselves fail the lookup for root too.
#[test]
fn a_lost_grub_file_is_a_failure_where_the_menu_cannot_be_looked_up() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "usr/bin/grub-mkconfig", "");
    fs::create_dir_all(root.path().join("boot")).unwrap();
    symlink("grub", root.path().join("boot/grub")).unwrap();

    let error = SystemBoot::new(root.path(), "/nonexistent")
        .grub()
        .unwrap_err();

    assert!(error.is_failure(), "{error}");
}

/// The capture without the variables' names, and bytes of no text.
#[test]
fn a_file_that_names_no_grub_variable_is_a_failure() {
    let root = tempfile::tempdir().unwrap();
    let boot = SystemBoot::new(root.path(), "/nonexistent");

    for junk in [DEFAULT_GRUB.replace("GRUB_", ""), "\0".repeat(64)] {
        write(root.path(), "etc/default/grub", &junk);

        let error = boot.grub().unwrap_err();

        assert!(error.is_failure(), "{error}");
    }

    for defaults in ["", "# GRUB_TIMEOUT=5\n"] {
        write(root.path(), "etc/default/grub", defaults);
        boot.grub().unwrap();
    }
}

#[test]
fn plymouth_themes_are_the_folders_with_a_theme_file_of_their_name() {
    let root = plymouth_system();
    let themes: Vec<PlymouthTheme> = [
        "bgrt",
        "details",
        "dr460nized",
        "fade-in",
        "glow",
        "script",
        "solar",
        "spinfinity",
        "spinner",
        "text",
        "tribar",
    ]
    .map(theme)
    .into();

    assert_eq!(
        SystemBoot::new(root.path(), "/nonexistent").plymouth(),
        Ok(PlymouthState {
            themes,
            current: Some(theme("dr460nized")),
        })
    );
}

/// The VM's themes plus a folder without a theme file, a plain file and a
/// theme whose name is an option, with the configured theme written with
/// blanks around `=`.
#[test]
fn odd_entries_of_the_theme_folder_are_no_themes() {
    let root = plymouth_system();
    let themes = root.path().join("usr/share/plymouth/themes");

    fs::create_dir_all(themes.join("empty")).unwrap();
    fs::write(themes.join("README"), "").unwrap();
    fs::create_dir_all(themes.join("-R")).unwrap();
    fs::write(themes.join("-R/-R.plymouth"), "").unwrap();
    write(
        root.path(),
        "etc/plymouth/plymouthd.conf",
        PLYMOUTHD_CONF.replacen("Theme=dr460nized", "Theme = spinner", 1),
    );

    let state = SystemBoot::new(root.path(), "/nonexistent")
        .plymouth()
        .unwrap();

    assert_eq!(state.themes.len(), 11);
    assert_eq!(state.current, Some(theme("spinner")));
}

/// What `plymouth-set-default-theme` does: a configured theme that is
/// not installed does not count, the distribution's default does. The
/// test removes the `dr460nized` folder the VM's config names.
#[test]
fn the_distributions_theme_counts_when_the_configured_one_is_gone() {
    let root = plymouth_system();
    fs::remove_dir_all(root.path().join("usr/share/plymouth/themes/dr460nized")).unwrap();

    let boot = SystemBoot::new(root.path(), "/nonexistent");

    assert_eq!(boot.plymouth().unwrap().current, Some(theme("bgrt")));

    fs::remove_file(root.path().join("usr/share/plymouth/plymouthd.defaults")).unwrap();
    assert_eq!(boot.plymouth().unwrap().current, None);
}

/// The distribution's file names another theme than the one in use.
#[test]
fn an_unreadable_plymouth_config_is_no_answer() {
    let root = plymouth_system();
    let config = root.path().join("etc/plymouth/plymouthd.conf");
    fs::remove_file(&config).unwrap();
    fs::create_dir_all(&config).unwrap();

    let read = SystemBoot::new(root.path(), "/nonexistent").plymouth();

    assert!(read.unwrap_err().is_failure());
}

#[test]
fn without_the_theme_folder_plymouth_is_not_installed() {
    let root = tempfile::tempdir().unwrap();

    assert_eq!(
        SystemBoot::new(root.path(), "/nonexistent").plymouth(),
        Err(ProbeError::Unavailable)
    );
}

/// The last program answers like the laptop but exits with 0.
#[test]
fn a_virtual_machine_is_what_detect_virt_names_with_exit_zero() {
    let root = tempfile::tempdir().unwrap();
    let (_kvm_folder, kvm) = fake_program(DETECT_VIRT, "", 0);
    let (_none_folder, none) = fake_program(BARE_METAL, "", 1);
    let (_odd_folder, odd) = fake_program(BARE_METAL, "", 0);

    assert_eq!(
        SystemBoot::new(root.path(), kvm).virtual_machine(),
        Ok(Machine::Virtual)
    );
    assert_eq!(
        SystemBoot::new(root.path(), none).virtual_machine(),
        Ok(Machine::Physical)
    );
    assert_eq!(
        SystemBoot::new(root.path(), odd).virtual_machine(),
        Ok(Machine::Physical)
    );
    assert_eq!(
        SystemBoot::new(root.path(), "/nonexistent/systemd-detect-virt").virtual_machine(),
        Err(ProbeError::Unavailable)
    );
}

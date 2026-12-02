use std::ffi::OsString;
use std::fs;
use std::path::Path;

use tempfile::TempDir;
use toolbox_gui_kit::desktop::family::Family;

use super::{DesktopFiles, is_look_file};

/// `~/.config/kdeglobals` of a Garuda Mokka install.
const MOKKA_KDEGLOBALS: &str = toolbox_gui_kit::testing::desktop::kde::INSTALLED_KDEGLOBALS;
/// Garuda's `/etc/skel/.config/gtk-3.0/settings.ini`, which names
/// Sweet-Dark.
const SKEL_GTK3_SETTINGS: &str =
    toolbox_gui_kit::testing::desktop::SKEL_ETC_SKEL_CONFIG_GTK_3_0_SETTINGS_INI;
const SKEL_GTK4_SETTINGS: &str =
    toolbox_gui_kit::testing::desktop::SKEL_ETC_SKEL_CONFIG_GTK_4_0_SETTINGS_INI;
const SKEL_GTK4_CSS: &str = toolbox_gui_kit::testing::desktop::SKEL_ETC_SKEL_CONFIG_GTK_4_0_GTK_CSS;
/// Sweet-Dark's `gtk-4.0/gtk.css`.
const SWEET_DARK: &str = toolbox_gui_kit::testing::desktop::gtk::THEME_GTK_4_0_CSS;

fn files_in(home: &Path) -> DesktopFiles {
    let home = home.to_owned();
    DesktopFiles::from_env(move |key| match key {
        "HOME" => Some(OsString::from(&home)),
        "XDG_DATA_DIRS" => Some(home.join("system").into_os_string()),
        "XDG_CONFIG_DIRS" => Some(home.join("etc-xdg").into_os_string()),
        _ => None,
    })
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn write_kdedefaults(home: &Path) {
    write(
        &home.join(".config/kdedefaults/kdeglobals"),
        toolbox_gui_kit::testing::desktop::kde::KDEDEFAULTS_KDEGLOBALS,
    );
}

#[test]
fn kde_reads_kdeglobals_from_the_config_folder() {
    let home = TempDir::new().unwrap();
    write(&home.path().join(".config/kdeglobals"), MOKKA_KDEGLOBALS);

    let desktop = files_in(home.path()).read(Family::Kde).desktop.unwrap();

    assert_eq!(desktop.colors.window.map(|window| window.r()), Some(30));
    assert_eq!(
        desktop.font.map(|font| font.family).as_deref(),
        Some("Inter")
    );
}

#[test]
fn gtk_reads_the_theme_css_then_the_users_css_over_it() {
    let home = TempDir::new().unwrap();
    write(
        &home.path().join(".config/gtk-3.0/settings.ini"),
        SKEL_GTK3_SETTINGS,
    );
    write(
        &home.path().join("system/themes/Sweet-Dark/gtk-4.0/gtk.css"),
        SWEET_DARK,
    );

    // Garuda's own `gtk.css` only imports a file of `_breeze` names, so
    // one definition is added to it.
    write(
        &home.path().join(".config/gtk-4.0/gtk.css"),
        &format!("{SKEL_GTK4_CSS}@define-color accent_bg_color #333333;\n"),
    );

    let desktop = files_in(home.path()).read(Family::Gtk).desktop.unwrap();

    assert_eq!(desktop.colors.window.map(|window| window.r()), Some(0x16));
    assert_eq!(desktop.colors.accent.map(|accent| accent.r()), Some(0x33));
    assert_eq!(desktop.icon_theme.as_deref(), Some("BeautyLine"));
}

#[test]
fn gtk_prefers_the_dark_css_of_a_theme_when_asked_for_dark() {
    let home = TempDir::new().unwrap();
    let theme = home.path().join(".local/share/themes/Sweet-Dark/gtk-4.0");

    write(
        &home.path().join(".config/gtk-4.0/settings.ini"),
        SKEL_GTK4_SETTINGS,
    );
    write(&theme.join("gtk-dark.css"), SWEET_DARK);

    // Sweet-Dark has no light variant, so its CSS is edited into one.
    write(
        &theme.join("gtk.css"),
        &SWEET_DARK.replace(
            "@define-color theme_bg_color #161925;",
            "@define-color theme_bg_color #eeeeee;",
        ),
    );

    let read = files_in(home.path()).read(Family::Gtk);

    assert_eq!(read.prefer_dark, Some(true));
    assert_eq!(
        read.desktop
            .and_then(|desktop| desktop.colors.window)
            .map(|window| window.r()),
        Some(0x16)
    );
}

#[test]
fn missing_files_give_nothing_and_no_error() {
    let home = TempDir::new().unwrap();
    let files = files_in(home.path());

    assert_eq!(files.read(Family::Kde).desktop, None);
    assert_eq!(files.read(Family::Gtk).desktop, None);
    assert_eq!(files.read(Family::Other).desktop, None);
}

#[test]
fn only_the_look_files_count_as_changes() {
    let home = TempDir::new().unwrap();

    assert!(is_look_file(&home.path().join(".config/kdeglobals")));
    assert!(is_look_file(&home.path().join(".config/gtk-4.0/gtk.css")));
    assert!(!is_look_file(&home.path().join(".config/kwinrc")));
}

/// The folders `freedesktop-icons` searches, from the same variables the
/// look files come from. A relative data folder counts as not set.
#[test]
fn the_icon_folders_follow_the_data_folders() {
    let files = DesktopFiles::from_env(|key| match key {
        "HOME" => Some(OsString::from("/home/user")),
        "XDG_DATA_HOME" => Some(OsString::from("relative/share")),
        "XDG_DATA_DIRS" => Some(OsString::from("/opt/share:relative:/usr/share")),
        _ => None,
    });

    let folders: Vec<_> = files.icon_folders();

    assert_eq!(
        folders,
        [
            "/opt/share/icons",
            "/opt/share/pixmaps",
            "/usr/share/icons",
            "/usr/share/pixmaps",
            "/home/user/.local/share/icons",
            "/home/user/.local/share/pixmaps",
            "/home/user/.icons",
            "/usr/share/pixmaps",
        ]
        .map(std::path::PathBuf::from)
    );
}

#[test]
fn kde_reads_the_icon_theme_from_the_kdedefaults_layer_under_the_users_file() {
    let home = TempDir::new().unwrap();
    write(&home.path().join(".config/kdeglobals"), MOKKA_KDEGLOBALS);
    write_kdedefaults(home.path());

    let desktop = files_in(home.path()).read(Family::Kde).desktop.unwrap();

    assert_eq!(desktop.icon_theme.as_deref(), Some("Tela-circle-dark"));
    assert_eq!(
        desktop.font.map(|font| font.family).as_deref(),
        Some("Inter"),
        "the user's own file still counts"
    );
}

#[test]
fn the_users_kdeglobals_wins_over_the_kdedefaults_layer() {
    let home = TempDir::new().unwrap();
    let own = format!("{MOKKA_KDEGLOBALS}\n[Icons]\nTheme=breeze-dark\n");
    write(&home.path().join(".config/kdeglobals"), &own);
    write_kdedefaults(home.path());

    let desktop = files_in(home.path()).read(Family::Kde).desktop.unwrap();

    assert_eq!(desktop.icon_theme.as_deref(), Some("breeze-dark"));
}

/// A file past the cap of a configuration file is not read at all, as no
/// real one comes near it.
#[test]
fn a_kdeglobals_past_the_cap_counts_as_missing() {
    let home = TempDir::new().unwrap();
    let padding = "#".repeat(toolbox_plan::MAX_CONFIG_BYTES);
    let padded = format!("{MOKKA_KDEGLOBALS}\n{padding}\n");
    write(&home.path().join(".config/kdeglobals"), &padded);

    let desktop = files_in(home.path()).read(Family::Kde).desktop;

    assert!(desktop.is_none(), "{desktop:?}");
}

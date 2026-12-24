use toolbox_catalog::{SchemeMode, ToggleCatalog};
use toolbox_cli::complete::{Masking, Names, PackState};
use toolbox_core::features::discover::Apps;
use toolbox_plan::{GrubMenu, GrubPlatform, LocaleName, PackageName, ShellPath, UnitName};
use toolbox_services::boot_menu::kept;
use toolbox_state::Snapshot;
use toolbox_state::accounts::Accounts;
use toolbox_state::locales::{SupportedLocales, parse_supported};
use toolbox_state::parts::{AvailableShells, InstalledPackages, SyncPackages};
use toolbox_state::services::{ActiveState, FileState};

use super::boot::{boot_entries, entry_ids};
use super::offered::app_ids;
use super::{
    app_categories, app_category, enabled_locale_names, group_names, guide_pages,
    installed_app_ids, installed_kernel_names, kernel_names, locale_names, pack_names,
    package_names, page_names, parameter_names, read, shell_names, unit_names, user_names,
};
use crate::lists::ServiceRow;
use crate::locales::PackRow;
use crate::testing::{group_of, user};

const CATALOG: &str = r#"
[[section]]
id = "containers"
title = "Containers"
icon = "x"

[[section.entry]]
id = "docker"
title = "Docker"
description = "The engine."
check = { package = "docker" }
"#;

/// The `grub.cfg` of a Garuda install in QEMU, UUIDs replaced by `x`.
const GRUB_CFG: &str = toolbox_plan::testing::grub::INSTALLED_GRUB_CFG;
/// `/usr/share/i18n/SUPPORTED` of the Lima VM.
const SUPPORTED: &str = toolbox_plan::testing::locales::SUPPORTED;

#[test]
fn tasks_and_pages_come_by_their_ids() {
    assert!(read(Names::Tasks).contains(&"chroot".to_owned()));
    assert!(page_names().contains(&"maintenance".to_owned()));
}

#[test]
fn boot_entries_leave_out_the_submenus() {
    let ids = entry_ids(GRUB_CFG, GrubPlatform::Efi);

    let masked = "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx";

    assert!(
        ids.contains(&format!("gnulinux-simple-{masked}")),
        "{ids:?}"
    );
    assert!(
        !ids.contains(&format!("gnulinux-advanced-{masked}")),
        "{ids:?}"
    );
    assert!(ids.contains(&"uefi-firmware".to_owned()), "{ids:?}");
    assert!(!entry_ids(GRUB_CFG, GrubPlatform::Pc).contains(&"uefi-firmware".to_owned()));
}

#[test]
fn accounts_name_the_people_and_every_group() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(Accounts {
        users: vec![user("ada", 1001), user("daemon", 2)],
        groups: vec![group_of("wheel", 998, &["ada"])],
    });

    assert_eq!(user_names(&snapshot), ["ada"]);
    assert_eq!(group_names(&snapshot), ["wheel"]);
}

#[test]
fn locales_come_as_the_commands_take_them() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(SupportedLocales(parse_supported(SUPPORTED)));

    let names = locale_names(&snapshot);

    for name in [
        "de_DE.UTF-8",
        "de_DE",
        "de_DE@euro",
        "sr_RS@latin",
        "C.UTF-8",
    ] {
        assert!(names.contains(&name.to_owned()), "{name}");
    }
}

#[test]
fn categories_are_the_catalog_file_names() {
    let categories = app_categories();

    assert_eq!(categories.len(), toolbox_catalog::APPS.len());
    assert!(categories.contains(&"internet".to_owned()));
    assert!(categories.contains(&"games".to_owned()));
}

/// The categories are a fixed set, as the values of `toggle list --page` are.
#[test]
fn an_unknown_category_is_a_usage_error_with_the_closest_one() {
    app_category("internet").unwrap();

    let refused = app_category("internt").unwrap_err();
    assert_eq!(refused.exit(), toolbox_cli::Exit::Usage);
    assert!(
        refused.message().ends_with("did you mean `internet`?"),
        "{refused:?}"
    );
}

#[test]
fn shells_come_as_full_paths() {
    let shells = AvailableShells(vec![
        ShellPath::new("/bin/sh").unwrap(),
        ShellPath::new("/usr/bin/fish").unwrap(),
    ]);

    assert_eq!(shell_names(&shells), ["/bin/sh", "/usr/bin/fish"]);
}

#[test]
fn nothing_read_gives_no_names() {
    let none: Vec<String> = Vec::new();

    assert_eq!(user_names(&Snapshot::default()), none);
    assert_eq!(locale_names(&Snapshot::default()), none);
    assert_eq!(entry_ids("", GrubPlatform::Efi), none);
}

#[test]
fn packages_come_by_their_names() {
    let found = ["gimp", "git"]
        .map(|name| PackageName::new(name).unwrap())
        .into();

    assert_eq!(package_names(&found), ["gimp", "git"]);
}

#[test]
fn packs_split_into_installed_and_not() {
    let pack = |package: &str, installed| PackRow {
        package: PackageName::new(package).unwrap(),
        program: PackageName::new("firefox").unwrap(),
        locale: LocaleName::new("de").unwrap(),
        installed,
    };

    let rows = [
        pack("firefox-i18n-de", false),
        pack("thunderbird-i18n-de", true),
    ];

    assert_eq!(pack_names(&rows, PackState::Missing), ["firefox-i18n-de"]);
    assert_eq!(
        pack_names(&rows, PackState::Installed),
        ["thunderbird-i18n-de"]
    );
}

#[test]
fn guide_pages_come_as_guide_show_takes_them() {
    let pages = guide_pages();

    assert!(pages.contains(&"cli".to_owned()), "{pages:?}");
    assert!(pages.iter().all(|page| !page.contains(".md")));
}

#[test]
fn no_boot_menu_gives_no_parameters() {
    assert_eq!(parameter_names(&Snapshot::default()), Vec::<String>::new());
}

#[test]
fn the_scheme_names_are_system_then_the_modes_schemes() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog");
    let catalog = toolbox_catalog::ColourSchemeCatalog::load(&dir).unwrap();

    let dark = super::scheme_names(&catalog, SchemeMode::Dark);
    let light = super::scheme_names(&catalog, SchemeMode::Light);

    assert_eq!(dark.first().map(String::as_str), Some("system"));
    assert!(dark.contains(&"nord".to_owned()));
    assert!(!dark.contains(&"nord-light".to_owned()));
    assert_eq!(light.get(1).map(String::as_str), Some("catppuccin-latte"));
}

#[test]
fn the_languages_are_system_then_those_the_setting_takes() {
    let offered = toolbox_services::i18n::offered();
    let codes = offered.iter().map(|(code, _)| code.as_str());
    let languages = read(Names::Languages);

    assert_eq!(
        languages,
        core::iter::once("system").chain(codes).collect::<Vec<_>>()
    );
    assert!(languages.contains(&"de-DE".to_owned()), "{languages:?}");
}

#[test]
fn headers_take_only_installed_kernels() {
    let snapshot = toolbox_core::testing::features::kernels::system();

    assert_eq!(installed_kernel_names(&snapshot), ["linux", "linux-lts"]);
    assert!(kernel_names(&snapshot).contains(&"linux-zen".to_owned()));
}

/// Only a `grub.cfg` the user may not read sends a Tab to the kept menu.
#[test]
fn boot_entries_come_from_the_kept_menu_where_grub_cfg_is_roots() {
    use std::io::ErrorKind::{NotFound, PermissionDenied};

    let file = tempfile::NamedTempFile::new().unwrap();
    let menu = "menuentry 'Garuda Linux' --id gnulinux-simple-x {\n}\n";
    kept::keep(
        file.path(),
        &GrubMenu::for_platform(menu, GrubPlatform::Efi),
    );
    let kept = Some(file.path());

    let from = |read: std::io::Result<String>, at| boot_entries(read, GrubPlatform::Efi, at);

    assert_eq!(
        from(Err(PermissionDenied.into()), kept),
        ["gnulinux-simple-x"]
    );
    assert_eq!(from(Err(NotFound.into()), kept), Vec::<String>::new());
    assert_eq!(
        from(Err(PermissionDenied.into()), None),
        Vec::<String>::new()
    );
    assert_eq!(
        from(Ok(GRUB_CFG.to_owned()), kept),
        entry_ids(GRUB_CFG, GrubPlatform::Efi)
    );
}

#[test]
fn the_log_levels_are_the_words_the_setting_takes() {
    assert_eq!(
        read(Names::LogLevels),
        ["error", "warn", "info", "debug", "trace"]
    );
}

#[test]
fn a_far_category_lists_the_categories() {
    let refused = app_category("nosuch").unwrap_err();
    let listed = format!("\nthe categories are {}", app_categories().join(", "));

    assert!(refused.message().ends_with(&listed), "{refused:?}");
}

#[test]
fn disable_offers_the_enabled_locales_only() {
    let supported = parse_supported(SUPPORTED);
    let enabled = supported
        .iter()
        .filter(|entry| entry.to_string() == "de_DE.UTF-8 UTF-8")
        .cloned()
        .collect();

    let mut snapshot = Snapshot::default();
    snapshot.insert(SupportedLocales(supported));
    snapshot.insert(toolbox_state::locales::EnabledLocales(enabled));

    assert_eq!(enabled_locale_names(&snapshot), ["de_DE.UTF-8"]);
}

#[test]
fn install_offers_only_the_apps_a_repository_has() {
    let catalog = ToggleCatalog::parse(CATALOG, "containers.toml").unwrap();
    let apps = Apps::new(vec![catalog]);
    let mut snapshot = Snapshot::default();
    snapshot.insert(SyncPackages::default());

    assert_eq!(app_ids(&apps, &snapshot), Vec::<String>::new());

    snapshot.insert(SyncPackages([PackageName::new("docker").unwrap()].into()));
    assert_eq!(app_ids(&apps, &snapshot), ["docker"]);
}

#[test]
fn remove_offers_the_installed_apps_only() {
    let catalog = ToggleCatalog::parse(CATALOG, "containers.toml").unwrap();
    let apps = Apps::new(vec![catalog]);
    let mut snapshot = Snapshot::default();

    assert_eq!(installed_app_ids(&apps, &snapshot), Vec::<String>::new());

    snapshot.insert(InstalledPackages(
        [PackageName::new("docker").unwrap()].into(),
    ));
    assert_eq!(installed_app_ids(&apps, &snapshot), ["docker"]);
}

#[test]
fn update_check_offers_never() {
    assert_eq!(read(Names::UpdateCheckWords), ["never"]);
}

#[test]
fn unit_commands_offer_the_units_they_can_act_on() {
    let row = |name: &str, file_state: &str| ServiceRow {
        name: UnitName::new(name).unwrap(),
        active: ActiveState::parse("inactive"),
        state: String::new(),
        at_boot: false,
        file_state: FileState::parse(file_state),
        description: None,
    };

    let rows = [
        row("sshd.service", "disabled"),
        row("cups.service", "masked"),
        row("NetworkManager-initrd.service", "masked-runtime"),
    ];

    assert_eq!(unit_names(&rows, Masking::Unmasked), ["sshd.service"]);
    assert_eq!(unit_names(&rows, Masking::Masked), ["cups.service"]);
    assert_eq!(unit_names(&rows, Masking::Any).len(), 3);
}

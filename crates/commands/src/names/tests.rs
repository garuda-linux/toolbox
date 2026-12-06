use toolbox_catalog::{SchemeMode, ToggleCatalog};
use toolbox_cli::complete::{Names, PackState};
use toolbox_plan::{
    GroupName, GrubPlatform, HomeDirectory, LocaleName, PackageName, ShellPath, UserName,
};
use toolbox_state::Snapshot;
use toolbox_state::accounts::{Accounts, Group, User};
use toolbox_state::locales::{SupportedLocales, parse_supported};
use toolbox_state::parts::AvailableShells;

use super::boot::{boot_entries, entry_ids};
use super::{
    app_categories, app_category, group_names, guide_pages, installed_kernel_names, kernel_names,
    locale_names, pack_names, package_names, page_names, parameter_names, read, shell_names,
    switch_ids, task_ids, user_names,
};
use crate::locales::PackRow;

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

fn user(name: &str, uid: u32) -> User {
    User {
        name: UserName::new(name).unwrap(),
        uid,
        gid: uid,
        gecos: toolbox_text::plain(""),
        home: Ok(HomeDirectory::new(format!("/home/{name}")).unwrap()),
        shell: Ok(ShellPath::new("/usr/bin/fish").unwrap()),
    }
}

#[test]
fn switches_and_tasks_come_by_their_ids() {
    let catalog = ToggleCatalog::parse(CATALOG, "test.toml").unwrap();

    assert_eq!(switch_ids(&[&catalog]), ["docker"]);
    assert!(task_ids().contains(&"clean-package-cache".to_owned()));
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
        groups: vec![Group {
            name: GroupName::new("wheel").unwrap(),
            gid: 998,
            members: [UserName::new("ada").unwrap()].into(),
        }],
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

#[test]
fn an_unknown_category_is_unavailable_with_the_closest_one() {
    app_category("internet").unwrap();

    let refused = app_category("internt").unwrap_err();
    assert_eq!(refused.exit(), toolbox_cli::Exit::Unavailable);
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

/// Only a `grub.cfg` the user may not read sends a Tab to the kept ids.
#[test]
fn boot_entries_come_from_the_kept_ids_where_grub_cfg_is_roots() {
    use std::io::ErrorKind::{NotFound, PermissionDenied};

    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), "gnulinux-simple-x\n").unwrap();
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

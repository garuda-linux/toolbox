use toolbox_catalog::ToggleCatalog;
use toolbox_plan::Toggle;
use toolbox_state::accounts::CurrentUser;
use toolbox_state::locales::{CurrentSystemLocale, EnabledLocales, SupportedLocales};
use toolbox_state::packages::{InstalledRivals, UnitOwners};
use toolbox_state::parts::{EnabledUnits, InstalledPackages, SyncPackages};

use super::{settle, take_back};
use crate::domains::{Locales, Packages, SystemUnits};
use crate::features::{locales, toggles, users};
use crate::test_support::{
    ada_in, entry_id, group_name, locale, locale_entry, package, packages, unit, user_name,
};
use crate::{ChangeSet, Snapshot};

const COMPONENTS: &str = r#"
[[section]]
id = "components"
title = "Components"
icon = "x"

[[section.entry]]
id = "pipewire"
title = "PipeWire"
description = "P"
check = { package = "pipewire-support" }
conflicts = ["pulseaudio"]

[[section.entry]]
id = "pulseaudio"
title = "PulseAudio"
description = "P"
check = { package = "pulseaudio-support" }
conflicts = ["pipewire"]

[[section.entry]]
id = "docker"
title = "Docker"
description = "D"
check = { package = "docker" }

[[section.entry]]
id = "docker-service"
title = "Docker service"
description = "D"
check = { service = "docker.service" }
requires = { all = ["docker"] }

[[section.entry]]
id = "docker-group"
title = "Docker users"
description = "D"
check = { group = "docker" }
requires = { all = ["docker"] }

[[section.entry]]
id = "compose"
title = "Docker Compose"
description = "D"
check = { package = "docker-compose" }
requires = { any = ["docker", "podman"] }

[[section.entry]]
id = "podman"
title = "Podman"
description = "P"
check = { package = "podman" }
"#;

const SETUP: &str = r#"
[[section]]
id = "setup"
title = "Setup"
icon = "x"

[[section.entry]]
id = "setup-docker"
title = "Docker"
description = "D"
check = { package = "docker" }
also = [{ package = "docker-compose" }, { service = "docker.socket" }]

[[section.entry]]
id = "gamemode"
title = "Gamemode"
description = "G"
check = { package = "gamemode" }
also = [{ package = "lib32-gamemode" }]

[[section.entry]]
id = "japanese"
title = "Japanese"
description = "J"
check = { package = "fcitx5-mozc" }
also = [{ package = "fcitx5-configtool" }]

[[section.entry]]
id = "korean"
title = "Korean"
description = "K"
check = { package = "fcitx5-hangul" }
also = [{ package = "fcitx5-configtool" }]
"#;

const INPUT: &str = r#"
[[section]]
id = "input"
title = "Input"
icon = "x"

[[section.entry]]
id = "configtool"
title = "Input settings"
description = "I"
check = { package = "fcitx5-configtool" }

[[section.entry]]
id = "theme"
title = "Input theme"
description = "I"
check = { package = "fcitx5-breeze" }
requires = { all = ["configtool"] }
"#;

const NONE: [&str; 0] = [];

fn catalogs() -> [ToggleCatalog; 2] {
    [
        ToggleCatalog::parse(COMPONENTS, "components.toml").unwrap(),
        ToggleCatalog::parse(SETUP, "setup.toml").unwrap(),
    ]
}

fn system(installed: &[&str]) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(packages(installed)));
    snapshot.insert(EnabledUnits::default());
    snapshot.insert(toolbox_state::packages::PackageGraph::default());
    snapshot.insert(ada_in(&[]));
    snapshot.insert(CurrentUser(user_name("ada")));
    snapshot
}

fn click(id: &str, wish: Toggle, snapshot: &Snapshot, changes: &mut ChangeSet) {
    let catalogs = catalogs();
    let catalog = catalogs
        .iter()
        .find(|catalog| catalog.entry(&entry_id(id)).is_some())
        .unwrap();

    toggles::toggle(catalog, &entry_id(id), wish, snapshot, changes)
        .unwrap_or_else(|refused| panic!("{id}: {refused:?}"));
}

fn on(ids: &[&str], snapshot: &Snapshot) -> ChangeSet {
    let mut changes = ChangeSet::default();
    for id in ids {
        click(id, Toggle::On, snapshot, &mut changes);
    }

    changes
}

/// The keys that left with `key`, and the keys that stayed.
fn without(
    domain: &str,
    key: &str,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> (Vec<String>, Vec<String>) {
    let [components, setup] = catalogs();
    let gone = take_back(domain, key, &[&components, &setup], snapshot, changes).unwrap();

    (
        gone.into_iter().map(|view| view.key).collect(),
        changes.views().into_iter().map(|view| view.key).collect(),
    )
}

#[test]
fn both_sides_of_a_swap_leave_together() {
    let system = system(&["pipewire-support"]);

    for key in ["pulseaudio-support", "pipewire-support"] {
        let mut changes = on(&["pulseaudio"], &system);
        let (gone, left) = without("packages", key, &system, &mut changes);

        assert_eq!(gone, ["pipewire-support", "pulseaudio-support"], "{key}");
        assert_eq!(left, NONE, "{key}");
    }
}

#[test]
fn a_taken_back_app_takes_the_switches_that_need_it() {
    let system = system(&[]);
    let mut changes = on(
        &["docker", "docker-service", "docker-group", "compose"],
        &system,
    );

    let (gone, left) = without("packages", "docker", &system, &mut changes);

    assert_eq!(gone.len(), 4);
    assert_eq!(left, NONE);
}

#[test]
fn what_another_catalog_brought_along_leaves_too() {
    let system = system(&[]);
    let mut changes = on(&["setup-docker", "docker-service"], &system);

    let (gone, left) = without("packages", "docker", &system, &mut changes);

    assert_eq!(
        gone,
        [
            "docker",
            "docker-compose",
            "docker.service",
            "docker.socket"
        ]
    );
    assert_eq!(left, NONE);
}

#[test]
fn a_page_that_takes_back_only_its_own_change_takes_the_rest_along() {
    let system = system(&[]);
    let before = on(&["setup-docker"], &system);
    let mut changes = before.clone();
    click("docker", Toggle::Off, &system, &mut changes);
    assert!(!changes.is_empty());

    let [components, setup] = catalogs();
    let gone = settle(&before, &mut changes, &[&components, &setup], &system);

    assert_eq!(gone.len(), 3);
    assert!(changes.is_empty());
}

#[test]
fn a_partner_taken_back_leaves_the_app_it_came_with() {
    let system = system(&[]);
    let mut changes = on(&["setup-docker"], &system);

    let (gone, left) = without("units", "docker.socket", &system, &mut changes);

    assert_eq!(gone, ["docker.socket"]);
    assert_eq!(left, ["docker", "docker-compose"]);
}

#[test]
fn a_partner_another_queued_app_needs_stays_until_that_one_leaves() {
    let system = system(&[]);
    let mut changes = on(&["japanese", "korean"], &system);

    let (_, left) = without("packages", "fcitx5-mozc", &system, &mut changes);
    assert_eq!(left, ["fcitx5-configtool", "fcitx5-hangul"]);

    let (_, rest) = without("packages", "fcitx5-hangul", &system, &mut changes);
    assert_eq!(rest, NONE);
}

/// The switch-off of acpid.service joins in the pass in which the input
/// settings leave, so the queue is as long as before.
#[test]
fn a_service_that_joins_does_not_hide_what_still_has_to_leave() {
    let mut system = system(&["acpid"]);
    let (acpid, configtool) = (package("acpid"), package("fcitx5-configtool"));
    system.insert(InstalledRivals(
        core::iter::once((configtool, acpid.clone())).collect(),
    ));
    system.insert(EnabledUnits([unit("acpid.service")].into()));
    system.insert(UnitOwners {
        system: [(unit("acpid.service"), acpid.clone())].into(),
        ..UnitOwners::default()
    });

    let input = ToggleCatalog::parse(INPUT, "input.toml").unwrap();
    let [_, setup] = catalogs();
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(acpid, Toggle::Off, &system);
    for name in ["fcitx5-mozc", "fcitx5-configtool", "fcitx5-breeze"] {
        changes.want::<Packages>(package(name), Toggle::On, &system);
    }

    take_back(
        "packages",
        "fcitx5-mozc",
        &[&input, &setup],
        &system,
        &mut changes,
    )
    .unwrap();

    let left: Vec<String> = changes.views().into_iter().map(|view| view.key).collect();
    assert_eq!(left, ["acpid", "acpid.service"]);
}

#[test]
fn a_removal_taken_back_takes_the_removals_it_brought() {
    let system = system(&["gamemode", "lib32-gamemode"]);
    let mut changes = ChangeSet::default();
    click("gamemode", Toggle::Off, &system, &mut changes);
    assert_eq!(changes.len(), 2);

    let (_, left) = without("packages", "gamemode", &system, &mut changes);

    assert_eq!(left, NONE);
}

#[test]
fn a_kernel_takes_its_headers_along() {
    let system = system(&[]);
    let mut changes = ChangeSet::default();
    for name in ["linux-lts", "linux-lts-headers", "linux-zen-headers"] {
        changes.want::<Packages>(package(name), Toggle::On, &system);
    }

    let (gone, left) = without("packages", "linux-lts", &system, &mut changes);

    assert_eq!(gone, ["linux-lts", "linux-lts-headers"]);
    assert_eq!(left, ["linux-zen-headers"]);
}

#[test]
fn a_new_group_takes_its_queued_members_along() {
    let system = system(&[]);
    let mut changes = ChangeSet::default();
    let group = group_name("gtel");
    users::add_group(&group, &mut changes, &system).unwrap();
    users::set_groups(&user_name("ada"), &[group].into(), &mut changes, &system).unwrap();
    assert_eq!(changes.len(), 2);

    let (_, left) = without("new-groups", "gtel", &system, &mut changes);

    assert_eq!(left, NONE);
}

#[test]
fn a_locale_takes_the_system_language_and_its_packs_along() {
    let french = locale_entry("fr_FR.UTF-8 UTF-8");
    let english = locale_entry("en_US.UTF-8 UTF-8");
    let mut system = system(&["firefox"]);
    system.insert(SyncPackages(packages(&["firefox-i18n-fr"])));
    system.insert(SupportedLocales(vec![english.clone(), french.clone()]));
    system.insert(EnabledLocales([english].into()));
    system.insert(CurrentSystemLocale(Some(locale("en_US.UTF-8"))));

    let mut changes = ChangeSet::default();
    changes.want::<Locales>(french, Toggle::On, &system);
    locales::choose_system(locale("fr_FR.UTF-8"), &mut changes, &system).unwrap();
    locales::view::add_missing_packs("", &mut changes, &system);
    assert_eq!(changes.len(), 3);

    let (_, left) = without("locales", "fr_FR.UTF-8 UTF-8", &system, &mut changes);

    assert_eq!(left, NONE);
}

#[test]
fn a_change_nothing_hangs_on_leaves_alone() {
    let system = system(&[]);
    let mut changes = on(&["docker"], &system);
    changes.want::<SystemUnits>(unit("sshd.service"), Toggle::On, &system);

    let (gone, left) = without("units", "sshd.service", &system, &mut changes);

    assert_eq!(gone, ["sshd.service"]);
    assert_eq!(left, ["docker"]);
}

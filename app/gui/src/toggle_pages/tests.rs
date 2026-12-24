use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use toolbox_catalog::ToggleCatalog;
use toolbox_core::ChangeSet;
use toolbox_core::features::toggles::Refusal;
use toolbox_core::testing::features::packages::node;
use toolbox_plan::{DnsProvider, EntryId, ShellPath, Toggle, UserName};
use toolbox_state::Snapshot;
use toolbox_state::accounts::{Accounts, CurrentUser, Group, User};
use toolbox_state::packages::{InstallReason, PackageGraph};
use toolbox_state::parts::InstalledPackages;
use toolbox_state::settings::CurrentDns;
use toolbox_system::Host;

use super::TogglePages;
use crate::catalogs::{CatalogId, Catalogs, Toggles};
use crate::command::{AppCommand, DiscoverCommand, TweakCommand};
use crate::page::PageId;
use crate::page_service::{Handled, PageService as _};

fn catalogs() -> Arc<Catalogs> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog");
    Arc::new(Catalogs::load(&dir))
}

/// Performance tweaks is installed and needs `efibootmgr`, which the system
/// keeps. It goes along with the tweaks unless it was asked for itself.
fn tweaks_with_efibootmgr(efibootmgr: InstallReason) -> Arc<Snapshot> {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(BTreeSet::from([
        "performance-tweaks".parse().unwrap(),
        "efibootmgr".parse().unwrap(),
    ])));
    snapshot.insert(PackageGraph(vec![
        node(
            "performance-tweaks",
            InstallReason::Explicit,
            &["efibootmgr"],
        ),
        node("efibootmgr", efibootmgr, &[]),
    ]));
    Arc::new(snapshot)
}

#[test]
fn a_refused_click_is_named_on_its_entry_until_its_cause_is_gone() {
    let mut pages = TogglePages::new(catalogs(), egui::Context::default());
    let changes = ChangeSet::default();
    let refusing = tweaks_with_efibootmgr(InstallReason::Dependency);
    let entry = EntryId::new("performance-tweaks").unwrap();
    let handled = pages.handle(
        &AppCommand::ToggleEntry {
            catalog: CatalogId::Settings,
            entry: entry.clone(),
            wish: Toggle::Off,
        },
        &changes,
        &refusing,
    );

    assert!(handled.queued().is_none());
    pages.recheck(&changes, &refusing);
    assert!(pages.refusal(CatalogId::Settings, &entry).is_some());
    assert_eq!(pages.refusal(CatalogId::Gaming, &entry), None);

    let other = EntryId::new("powersave-tweaks").unwrap();
    assert_eq!(pages.refusal(CatalogId::Settings, &other), None);

    let taking = tweaks_with_efibootmgr(InstallReason::Explicit);
    pages.recheck(&changes, &taking);
    assert_eq!(pages.refusal(CatalogId::Settings, &entry), None);
}

#[test]
fn another_page_s_dismissal_is_not_taken() {
    let mut pages = TogglePages::default();

    let handled = pages.receive(
        &AppCommand::DismissRefusal(PageId::Kernels),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(!handled.is_taken());
}

/// Without a loaded catalog the click is the page's all the same, so App
/// does not run it a second time.
#[test]
fn a_click_on_an_unloaded_catalog_is_taken_and_changes_nothing() {
    let mut pages = TogglePages::default();

    let handled = pages.handle(
        &AppCommand::ToggleEntry {
            catalog: CatalogId::Gaming,
            entry: EntryId::new("steam").unwrap(),
            wish: Toggle::On,
        },
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(handled.is_taken());
    assert!(handled.queued().is_none());
}

/// Discover's switches meet the same guards. A refused one stays on the
/// page with its reason until dismissed, instead of a line in the log.
#[test]
fn a_refused_app_click_keeps_its_reason_until_dismissed() {
    let mut pages = TogglePages::default();

    let handled = pages.handle(
        &AppCommand::Discover(DiscoverCommand::Toggle {
            app: EntryId::new("nope").unwrap(),
            wish: Toggle::On,
        }),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(handled.is_taken());
    assert!(handled.queued().is_none());
    assert_eq!(
        pages.app_refusal().map(|refused| refused.refusal),
        Some(Refusal::Unknown)
    );

    let dismissed = pages.receive(
        &AppCommand::DismissRefusal(PageId::Discover),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(dismissed.is_taken());
    assert_eq!(pages.app_refusal(), None);
}

#[test]
fn a_reveal_is_no_click() {
    let mut pages = TogglePages::default();

    let handled = pages.handle(
        &AppCommand::Discover(DiscoverCommand::Reveal("Firefox".to_owned())),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(!handled.is_taken());
}

#[test]
fn a_dns_choice_is_queued() {
    let mut pages = TogglePages::default();
    let mut snapshot = Snapshot::default();
    snapshot.insert(CurrentDns::Provider(DnsProvider::Default));

    let handled = pages.handle(
        &AppCommand::Tweak(TweakCommand::Dns(DnsProvider::Quad9)),
        &ChangeSet::default(),
        &snapshot,
    );

    assert!(handled.is_taken());
    assert!(handled.queued().is_some_and(|edit| edit.len() == 1));
}

#[test]
fn the_dns_the_system_uses_is_not_queued() {
    let mut pages = TogglePages::default();
    let mut snapshot = Snapshot::default();
    snapshot.insert(CurrentDns::Provider(DnsProvider::Quad9));

    let handled = pages.handle(
        &AppCommand::Tweak(TweakCommand::Dns(DnsProvider::Quad9)),
        &ChangeSet::default(),
        &snapshot,
    );

    assert!(handled.queued().is_some_and(ChangeSet::is_empty));
}

/// Before the probe names the account there is nobody to give the shell.
#[test]
fn a_shell_before_the_account_is_known_queues_nothing_and_says_so() {
    let mut pages = TogglePages::default();

    let handled = pages.handle(
        &AppCommand::Tweak(TweakCommand::Shell(ShellPath::new("/bin/fish").unwrap())),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(handled.queued().is_none());
    assert_eq!(
        note(&handled),
        "The login shell was not queued because your account has not been read. Read the system again, then choose it once more."
    );
}

/// A catalog where turning on the shell should drop Ada's primary group.
fn rivals() -> Arc<Catalogs> {
    let catalog = ToggleCatalog::parse(
        r#"
[[section]]
id = "shells"
title = "Shells"
icon = "x"

[[section.entry]]
id = "primary-group"
title = "Primary group"
description = "G"
check = { group = "ada" }

[[section.entry]]
id = "fish"
title = "Fish"
description = "S"
check = { package = "fish" }
conflicts = ["primary-group"]
"#,
        "test.toml",
    )
    .unwrap();

    Arc::new(Catalogs {
        components: Toggles {
            catalog: Ok(catalog),
            ..Toggles::default()
        },
        ..Catalogs::default()
    })
}

fn ada() -> Snapshot {
    let mut snapshot = Snapshot::default();
    let name: UserName = "ada".parse().unwrap();
    snapshot.insert(CurrentUser(name.clone()));
    snapshot.insert(Accounts {
        users: vec![User {
            name: name.clone(),
            uid: 1000,
            gid: 1000,
            gecos: toolbox_text::plain(""),
            home: Ok("/home/ada".parse().unwrap()),
            shell: Ok(ShellPath::new("/bin/bash").unwrap()),
        }],
        groups: vec![Group {
            name: "ada".parse().unwrap(),
            gid: 1000,
            members: BTreeSet::from([name.clone()]),
        }],
    });
    snapshot.insert(Host {
        user: Some(name),
        ..Host::default()
    });
    snapshot
}

fn note(handled: &Handled) -> &str {
    let [AppCommand::Toast { kind: _, text }] = handled.asked() else {
        panic!("not one note: {:?}", handled.asked());
    };

    text
}

/// The click goes on, and a note names the switch that stays.
#[test]
fn a_rival_that_stays_on_is_named_in_a_note() {
    let mut pages = TogglePages::new(rivals(), egui::Context::default());

    let handled = pages.handle(
        &AppCommand::ToggleEntry {
            catalog: CatalogId::Components,
            entry: EntryId::new("fish").unwrap(),
            wish: Toggle::On,
        },
        &ChangeSet::default(),
        &ada(),
    );

    assert!(handled.queued().is_some_and(|edit| edit.len() == 1));
    assert_eq!(
        note(&handled),
        "Primary group conflicts with Fish but stays on. ada is the primary group of a user, so it stays."
    );
}

/// System Tweaks has no banner for a refused click.
#[test]
fn a_shell_the_users_page_refuses_is_told_in_a_note() {
    let mut pages = TogglePages::default();

    let handled = pages.handle(
        &AppCommand::Tweak(TweakCommand::Shell(ShellPath::new("/bin/fish").unwrap())),
        &ChangeSet::default(),
        &ada(),
    );

    assert!(handled.queued().is_none());
    let text = note(&handled);
    assert!(text.contains("/etc/shells"), "{text}");
}

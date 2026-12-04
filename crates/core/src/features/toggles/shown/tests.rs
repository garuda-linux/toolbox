use toolbox_catalog::{Check, ToggleCatalog};
use toolbox_plan::{Toggle, UnitName};
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::{Control, Entry, Tally, control, sections, unknown};
use crate::domains::Packages;
use crate::features::toggles::EntryState;
use crate::test_support::{package, packages};
use crate::{ChangeSet, Snapshot};

const CATALOG: &str = r#"
[[section]]
id = "audio"
title = "Audio"
icon = "audio-volume-high"

[[section.entry]]
id = "pipewire-support"
title = "PipeWire"
description = "Sound."
check = { package = "pipewire-support" }

[[section.entry]]
id = "jack-support"
title = "JACK"
description = "Studio sound."
check = { package = "jack-support" }
requires = { all = ["pipewire-support"] }

[[section]]
id = "printing"
title = "Printing"
icon = "printer"

[[section.entry]]
id = "printing-support"
title = "Printing"
description = "Printers."
check = { package = "printing-support" }
"#;

fn catalog() -> ToggleCatalog {
    ToggleCatalog::parse(CATALOG, "components.toml").unwrap()
}

fn snapshot() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(packages(&["pipewire-support"])));
    snapshot.insert(SyncPackages(packages(&[
        "pipewire-support",
        "jack-support",
    ])));
    snapshot
}

#[test]
fn entries_come_with_their_state_and_needs() {
    let catalog = catalog();
    let shown = sections(&catalog, &snapshot(), &ChangeSet::default(), &[]);

    let audio = shown.first().unwrap();
    assert_eq!(audio.section.id().as_str(), "audio");
    let ids: Vec<&str> = audio
        .entries
        .iter()
        .map(|entry| entry.entry.id().as_str())
        .collect();

    assert_eq!(ids, ["pipewire-support", "jack-support"]);

    let pipewire = audio.entries.first().unwrap();
    assert!(pipewire.state.shown_on());
    assert!(pipewire.known());

    let jack = audio.entries.get(1).unwrap();
    assert!(!jack.state.shown_on());
    assert!(jack.changeable());
    let needs: Vec<&str> = jack.requires.iter().map(|entry| entry.title()).collect();
    assert_eq!(needs, ["PipeWire"]);
    assert!(!jack.requires_any);
}

#[test]
fn what_the_system_cannot_install_and_empty_sections_are_left_out() {
    let catalog = catalog();
    let shown = sections(&catalog, &snapshot(), &ChangeSet::default(), &[]);

    let ids: Vec<&str> = shown
        .iter()
        .map(|section| section.section.id().as_str())
        .collect();

    assert_eq!(ids, ["audio"]);
}

#[test]
fn a_queued_wish_shows_and_counts_as_on() {
    let catalog = catalog();
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("jack-support"), Toggle::On, &snapshot);

    let shown = sections(&catalog, &snapshot, &changes, &[]);

    let jack = shown.first().unwrap().entries.get(1).unwrap();
    assert!(jack.state.shown_on());
    assert_eq!(jack.state.queued, Some(Toggle::On));
    assert_eq!(shown.first().unwrap().on(), 2);
}

#[test]
fn entries_without_a_read_state_are_counted() {
    let catalog = catalog();
    let mut snapshot = Snapshot::default();
    snapshot.insert(SyncPackages(packages(&[
        "pipewire-support",
        "jack-support",
    ])));

    let shown = sections(&catalog, &snapshot, &ChangeSet::default(), &[]);

    assert_eq!(unknown(&shown), 2);
}

#[test]
fn a_section_without_installed_packages_is_not_read() {
    let catalog = catalog();
    let mut unread = Snapshot::default();
    unread.insert(SyncPackages(packages(&[
        "pipewire-support",
        "jack-support",
    ])));

    let read = sections(&catalog, &snapshot(), &ChangeSet::default(), &[]);
    let shown = sections(&catalog, &unread, &ChangeSet::default(), &[]);

    assert!(read.first().unwrap().read(|_| true));
    assert!(!shown.first().unwrap().read(|_| true));
    assert!(shown.first().unwrap().read(|_| false), "nothing kept");
}

#[test]
fn a_queued_wish_counts_as_read() {
    let catalog = catalog();
    let mut unread = Snapshot::default();
    unread.insert(SyncPackages(packages(&["pipewire-support"])));
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("pipewire-support"), Toggle::On, &unread);

    let shown = sections(&catalog, &unread, &changes, &[]);
    let audio = shown.first().unwrap();

    assert!(!audio.entries.first().unwrap().unread());
    assert!(audio.read(|entry| entry.entry.id().as_str() == "pipewire-support"));
}

#[test]
fn a_package_installs_removes_or_takes_back() {
    let catalog = catalog();
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("jack-support"), Toggle::On, &snapshot);

    let shown = sections(&catalog, &snapshot, &changes, &[]);
    let audio = shown.first().unwrap();
    let controls: Vec<Control> = audio.entries.iter().map(Entry::control).collect();
    assert_eq!(controls, [Control::Remove, Control::TakeBack]);

    let fresh = sections(&catalog, &snapshot, &ChangeSet::default(), &[]);
    let jack = fresh.first().unwrap().entries.get(1).unwrap();
    assert_eq!(jack.control(), Control::Install);
}

#[test]
fn an_unread_package_offers_install_and_a_service_switches() {
    let unread = EntryState {
        system: None,
        queued: None,
        available: true,
        kept: None,
    };

    let pipewire = Check::Package(package("pipewire-support"));
    let sshd = Check::Service(UnitName::new("sshd.service").unwrap());

    assert_eq!(control(&pipewire, unread), Control::Install);
    assert_eq!(control(&sshd, unread), Control::Switch);
}

#[test]
fn a_tally_counts_on_and_total_among_the_kept_entries() {
    let catalog = catalog();
    let shown = sections(&catalog, &snapshot(), &ChangeSet::default(), &[]);
    let audio = shown.first().unwrap();

    assert_eq!(audio.tally(|_| true), Tally { on: 1, total: 2 });
    assert_eq!(
        audio.tally(|entry| entry.entry.id().as_str() == "jack-support"),
        Tally { on: 0, total: 1 }
    );
    assert_eq!(audio.tally(|_| false), Tally { on: 0, total: 0 });
}

#[test]
fn tallies_add_up_to_the_page_count() {
    let tallies = [Tally { on: 1, total: 2 }, Tally { on: 0, total: 3 }];

    assert_eq!(
        tallies.into_iter().sum::<Tally>(),
        Tally { on: 1, total: 5 }
    );
    assert_eq!(
        core::iter::empty::<Tally>().sum::<Tally>(),
        Tally::default()
    );
}

/// An installed package the protected list keeps shows on, with its
/// reason, and its switch rests. The shipped Components catalog has such
/// an entry for `networkmanager`.
#[test]
fn a_protected_installed_entry_is_kept() {
    use toolbox_plan::Protection;

    let text = format!(
        "{CATALOG}\n[[section]]\nid = \"network\"\ntitle = \"Network\"\nicon = \"network-wired\"\n\n\
         [[section.entry]]\nid = \"networkmanager\"\ntitle = \"NetworkManager\"\n\
         description = \"Connections.\"\ncheck = {{ package = \"networkmanager\" }}\n"
    );

    let catalog = ToggleCatalog::parse(&text, "components.toml").unwrap();
    let mut snapshot = snapshot();
    snapshot.insert(InstalledPackages(packages(&[
        "pipewire-support",
        "networkmanager",
    ])));

    let shown = sections(&catalog, &snapshot, &ChangeSet::default(), &[]);
    let network = shown.last().unwrap().entries.first().unwrap();
    let pipewire = shown.first().unwrap().entries.first().unwrap();

    assert_eq!(network.state.kept, Some(Protection::Network));
    assert!(!network.changeable());
    assert_eq!(pipewire.state.kept, None);
}

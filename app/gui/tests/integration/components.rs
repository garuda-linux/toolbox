//! The Components page: sections, a click that queues and takes back, the
//! search, refusals, entries that wait and states that could not be read.

use std::collections::BTreeSet;
use std::fs;

use egui::accesskit::Role;
use egui::{Key, Modifiers, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use tempfile::TempDir;
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_gui::catalogs::Catalogs;
use toolbox_gui::{App, DesktopPorts, Setup, SystemPorts, snapshot};
use toolbox_plan::protocol::Mode;
use toolbox_services::queue::Queue;
use toolbox_state::Snapshot;
use toolbox_state::accounts::{Accounts, CurrentUser, Group, User};
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::InstalledPackages;

use crate::common::{HEIGHT, button, packages, queued_shown, type_into, wheel, window};
use crate::discover::source_catalogs;
use crate::look::look_for;
use crate::system::first_read;

const OWN_GROUP: &str = r#"
[[section]]
id = "groups"
title = "Groups"
icon = "computer"

[[section.entry]]
id = "own-group"
title = "Own group"
description = "The primary group of the test user."
check = { group = "nico" }
"#;

fn installed(names: &[&str]) -> InstalledPackages {
    InstalledPackages(packages(names))
}

/// The app on the Components page with `catalogs`, after the first read
/// of a system that looks like `system`.
fn app(catalogs: Catalogs, system: Snapshot, mode: Mode) -> (Harness<'static, App>, Runtime) {
    app_on(catalogs, system, mode, Theme::Dark)
}

fn app_on(
    catalogs: Catalogs,
    system: Snapshot,
    mode: Mode,
    theme: Theme,
) -> (Harness<'static, App>, Runtime) {
    let runtime = Runtime::new().unwrap();
    let handle = runtime.handle().clone();
    let look = look_for(&runtime, theme);

    let mut harness = window(HEIGHT).with_theme(theme).build_eframe(move |cc| {
        let probe = move || (system.clone(), Vec::new());
        let setup = Setup {
            queue: Queue::in_memory(ChangeSet::default()),
            catalogs,
            mode,
            desktop: DesktopPorts {
                look,
                ..DesktopPorts::default()
            },
            system: SystemPorts {
                snapshot: Some(snapshot::spawn(
                    &handle,
                    toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
                    probe,
                )),
                ..SystemPorts::default()
            },
            ..Setup::default()
        };

        App::new(cc, setup)
    });

    first_read(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num3);
    harness.run();
    (harness, runtime)
}

pub fn components(system: Snapshot) -> (Harness<'static, App>, Runtime) {
    components_on(system, Theme::Dark)
}

pub fn components_on(system: Snapshot, theme: Theme) -> (Harness<'static, App>, Runtime) {
    app_on(source_catalogs(), system, Mode::Run, theme)
}

/// A system read in full with PipeWire installed, so no section counts
/// "?".
pub fn with_pipewire() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(installed(&["pipewire-support"]));
    snapshot.insert(PackageGraph::default());
    crate::snapshots::read_in_full(snapshot)
}

#[test]
fn sections_show_and_a_click_queues_and_takes_back() {
    let (mut harness, _runtime) = components(with_pipewire());
    assert!(harness.query_by_label("1/8").is_some());

    button(&harness, "Install PulseAudio").click();
    harness.run();
    assert!(queued_shown(&harness));
    assert!(harness.query_by_label("Queued: install").is_some());

    button(&harness, "Unqueue PulseAudio").click();
    harness.run();
    assert!(!queued_shown(&harness));
}

#[test]
fn an_entry_waits_for_what_it_needs() {
    let mut system = Snapshot::default();
    system.insert(installed(&[]));
    let (mut harness, _runtime) = components(system);

    // Rows below the window are not laid out, so the search brings it up.
    type_into(&mut harness, "Search this page", "jamesdsp");

    assert!(
        button(&harness, "Install JamesDSP")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        harness
            .query_all_by_label("Needs PipeWire")
            .next()
            .is_some()
    );
}

#[test]
fn the_search_keeps_matching_entries_and_says_when_none_match() {
    let (mut harness, _runtime) = components(with_pipewire());

    type_into(&mut harness, "Search this page", "jamesdsp");
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Install JamesDSP")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Install PulseAudio")
            .is_none()
    );

    type_into(&mut harness, "Search this page", "zzz");
    harness.run();
    assert!(
        harness
            .query_by_label("Nothing matches “jamesdspzzz”")
            .is_some()
    );

    harness
        .query_all_by_role_and_label(Role::Button, "Clear Search")
        .last()
        .expect("the empty state's Clear search")
        .click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Install PulseAudio")
            .is_some()
    );
}

/// The Setup Assistant reads a catalog of its own.
#[test]
fn a_catalog_that_cannot_be_read_is_named() {
    let empty = TempDir::new().unwrap();
    let catalogs = Catalogs::load(empty.path());
    let (mut harness, _runtime) = app(catalogs, with_pipewire(), Mode::Run);

    harness.get_by_label_contains("components.toml: No such file");

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Num2);
    harness.run();
    harness.get_by_label_contains("setup.toml: No such file");
}

#[test]
fn entries_without_a_read_state_are_told_once() {
    let (harness, _runtime) = components(Snapshot::default());

    assert!(
        harness
            .query_by_label_contains("could not be read, so their rows may show the wrong state")
            .is_some()
    );
    assert!(
        harness.query_by_label("State not known.").is_none(),
        "a row repeats the page banner"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Read Again")
            .is_some()
    );

    let pulse = harness.get_by_role_and_label(Role::Button, "Install PulseAudio");
    assert_eq!(
        pulse.accesskit_node().description().as_deref(),
        Some("State not known."),
        "a screen reader still hears it per row"
    );
}

#[test]
fn a_refused_click_says_why_in_its_row() {
    let folder = TempDir::new().unwrap();
    fs::write(folder.path().join("components.toml"), OWN_GROUP).unwrap();
    let user = "nico".parse().unwrap();
    let mut system = Snapshot::default();
    system.insert(Accounts {
        users: vec![User {
            name: "nico".parse().unwrap(),
            uid: 1000,
            gid: 1000,
            gecos: toolbox_text::plain(""),
            home: Ok("/home/nico".parse().unwrap()),
            shell: Ok("/usr/bin/bash".parse().unwrap()),
        }],
        groups: vec![Group {
            name: "nico".parse().unwrap(),
            gid: 1000,
            members: BTreeSet::new(),
        }],
    });
    system.insert(CurrentUser(user));
    let (mut harness, _runtime) = app(Catalogs::load(folder.path()), system, Mode::Run);

    button(&harness, "Disable Own group").click();
    harness.run();
    assert!(
        harness
            .query_by_label("nico is the primary group of a user, so it stays.")
            .is_some()
    );

    assert!(harness.query_by_label("Dismiss").is_none());
}

#[test]
fn a_dry_run_says_so_in_the_status_bar() {
    let (harness, _runtime) = app(Catalogs::default(), Snapshot::default(), Mode::DryRun);

    assert!(
        harness
            .query_by_label("Test mode: nothing is changed.")
            .is_some()
    );
}

#[test]
fn the_page_header_stays_while_the_page_scrolls() {
    let (mut harness, _runtime) = components(with_pipewire());
    let search = |window: &Harness<'static, App>| {
        window
            .get_by_role_and_label(Role::TextInput, "Search this page")
            .rect()
    };

    let before = search(&harness);
    let row = button(&harness, "Install PulseAudio").rect();

    wheel(&harness, row.center(), egui::vec2(0.0, -300.0));
    harness.run();

    let after = button(&harness, "Install PulseAudio").rect();
    assert!(after.top() < row.top() - 100.0, "the page scrolled");
    assert_eq!(search(&harness), before);
}

#[test]
fn during_a_search_a_chip_counts_its_matches() {
    let (mut harness, _runtime) = components(with_pipewire());
    let audio = |shown: &Harness<'static, App>| {
        shown
            .get_all_by_role(Role::Button)
            .filter_map(|node| node.accesskit_node().label())
            .find(|label| label.starts_with("Audio "))
            .unwrap()
    };

    assert_eq!(audio(&harness), "Audio 1/8");

    type_into(&mut harness, "Search this page", "jamesdsp");
    assert_eq!(audio(&harness), "Audio 0/1");
}

/// The header remembers how wide its controls came out. A page with a
/// narrow header before this one must not leave the search that little room.
#[test]
fn the_search_keeps_its_width_after_a_page_with_a_narrower_header() {
    for before in ["Kernels", "Services"] {
        let mut harness = crate::common::launch(Setup::default());
        harness.get_by_role_and_label(Role::Tab, before).click();
        harness.run();
        harness
            .get_by_role_and_label(Role::Tab, "Components")
            .click();
        harness.run();

        let wanted = toolbox_gui_kit::tokens::current(&harness.ctx)
            .sizes
            .search_width;

        let search = harness
            .get_by_role_and_label(Role::TextInput, "Search this page")
            .rect();

        assert!(
            (search.width() - wanted).abs() < 0.5,
            "after {before} the search is {} wide",
            search.width()
        );
    }
}

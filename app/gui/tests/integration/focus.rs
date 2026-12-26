//! The keyboard's way through the window: the sidebar, then the page's
//! header, then its body, the status bar last, and no stop without a name.

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{self, NodeT as _, Queryable as _};
use toolbox_gui::{App, Setup, StartState};
use toolbox_services::page::PageId;

use crate::common::launch_in;

fn app(page: PageId) -> Harness<'static, App> {
    let setup = Setup {
        catalogs: crate::discover::source_catalogs(),
        start: StartState {
            open: Some(page),
            ..StartState::default()
        },
        ..Setup::default()
    };

    launch_in(toolbox_gui_kit::testing::harness(1100.0, 760.0), setup)
}

fn stops(harness: &mut Harness<'static, App>) -> Vec<String> {
    let mut seen = Vec::new();
    for _ in 0_u8..120 {
        harness.key_press(Key::Tab);
        harness.run();

        let focused = harness
            .query_all(kittest::by())
            .find(|node| node.accesskit_node().is_focused())
            .map(|node| node.accesskit_node().label().unwrap_or_default());

        let Some(name) = focused else { break };
        if seen.first() == Some(&name) {
            break;
        }

        seen.push(name);
    }

    seen
}

fn press(harness: &mut Harness<'static, App>, key: Key) {
    harness.key_press(key);
    harness.run();
}

fn entry<'tree>(
    harness: &'tree Harness<'static, App>,
    name: &'static str,
) -> egui_kittest::Node<'tree> {
    harness.get_by_role_and_label(egui::accesskit::Role::Tab, name)
}

fn position(stops: &[String], name: &str) -> usize {
    stops
        .iter()
        .position(|stop| stop == name)
        .unwrap_or_else(|| panic!("{name} is no Tab stop: {stops:?}"))
}

#[test]
fn the_header_comes_before_the_body_and_the_status_bar_last() {
    // The search shows once a list exists, so the units are read first.
    let (mut harness, _runtime) = crate::services::services();
    let stops = stops(&mut harness);

    let sidebar = position(&stops, "Services");
    let search = position(&stops, "Search services");

    // The chip carries its count once the units were read.
    let filter = stops
        .iter()
        .position(|stop| stop.starts_with("Running"))
        .unwrap_or_else(|| panic!("the Running chip is no Tab stop: {stops:?}"));

    assert!(sidebar < search, "the sidebar after the header: {stops:?}");
    assert!(search < filter, "the body before the header: {stops:?}");

    let tabs = position(&stops, "System");
    let refresh = position(&stops, "Read Again");
    assert!(tabs < refresh, "refresh before the tabs: {stops:?}");
}

/// The entries are one stop, on the open page, and the arrows go through the
/// list and the foot under it.
#[test]
fn the_sidebar_takes_one_tab_stop_on_the_open_page() {
    let (mut harness, _runtime) = crate::services::services();
    let stops = stops(&mut harness);
    let entries = ["Home", "Kernels", "Settings", "About"];
    assert!(
        !stops.iter().any(|stop| entries.contains(&stop.as_str())),
        "more than the open page's entry is a stop: {stops:?}"
    );

    while !entry(&harness, "Services").is_focused() {
        press(&mut harness, Key::Tab);
    }

    for (key, reached) in [
        (Key::ArrowDown, "System Tweaks"),
        (Key::End, "About"),
        (Key::ArrowUp, "User Guide"),
        (Key::Home, "Home"),
    ] {
        press(&mut harness, key);

        assert!(entry(&harness, reached).is_focused(), "after {key:?}");
    }

    let view = harness.ctx.content_rect();
    assert!(view.contains_rect(entry(&harness, "Home").rect()));

    press(&mut harness, Key::Enter);
    assert_eq!(
        entry(&harness, "Home").accesskit_node().is_selected(),
        Some(true),
        "Enter opens the page"
    );

    // The search above is one press back, not one per entry.
    harness.key_press_modifiers(egui::Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert!(!entry(&harness, "Home").is_focused());
}

/// Search, sort, tabs and Read Again stand in this order from left to right.
#[test]
fn a_page_headers_controls_take_tab_from_left_to_right() {
    let (mut harness, _runtime) = crate::services::services();
    let stops = stops(&mut harness);

    let names = ["Search services", "Sort services", "System", "Read Again"];
    let at = names.map(|name| position(&stops, name));
    assert!(at.is_sorted(), "{names:?} at {at:?}: {stops:?}");

    let left_edges = names.map(|name| {
        harness
            .query_all_by_label(name)
            .map(|node| node.rect())
            .find(|rect| rect.top() < 60.0)
            .unwrap_or_else(|| panic!("{name} is not in the header"))
            .left()
    });

    assert!(left_edges.is_sorted(), "{names:?} at {left_edges:?}");
}

#[test]
fn every_tab_stop_has_a_name() {
    for page in [
        PageId::Home,
        PageId::Settings,
        PageId::Services,
        PageId::Maintenance,
    ] {
        let mut harness = app(page);
        let stops = stops(&mut harness);

        assert!(!stops.is_empty(), "{page:?} has no Tab stop");
        assert!(
            stops.iter().all(|name| !name.trim().is_empty()),
            "{page:?} has a Tab stop without a name: {stops:?}"
        );
    }
}

#[test]
fn the_status_bar_is_the_last_stop_of_the_window() {
    let (mut harness, _runtime, _answer, _reads) = crate::system::failed_units_bar();

    let stops = stops(&mut harness);
    let page = position(&stops, "Home");
    let bar = stops
        .iter()
        .rposition(|stop| stop == "Read Again")
        .unwrap_or_else(|| panic!("the status bar has no Read again: {stops:?}"));

    assert!(page < bar, "the status bar before the sidebar: {stops:?}");
    assert_eq!(
        bar,
        stops.len() - 1,
        "stops after the status bar: {stops:?}"
    );
}

#[test]
fn a_rows_controls_take_tab_from_left_to_right() {
    let mut harness = app(PageId::Discover);
    let stops = stops(&mut harness);

    let menu = stops
        .iter()
        .position(|stop| stop.starts_with("More for "))
        .unwrap_or_else(|| panic!("no row menu among {stops:?}"));

    let app = stops[menu].trim_start_matches("More for ").to_owned();

    // The button is named by its action and the app, as Install AbiWord.
    let control = format!(" {app}");
    assert!(
        stops
            .iter()
            .rposition(|stop| stop.ends_with(&control) && !stop.starts_with("More for "))
            .is_some_and(|button| menu < button),
        "the menu of {app} sits left of its button and comes first"
    );
}

#[test]
fn after_apply_the_focus_moves_into_the_console() {
    let mut harness = crate::changes::app_with(&["firefox"]);
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Apply")
        .click();
    for _ in 0_u8..20 {
        harness.run();
    }

    let focused = harness
        .query_all(kittest::by())
        .find(|node| node.accesskit_node().is_focused())
        .and_then(|node| node.accesskit_node().label());

    assert!(
        focused
            .as_deref()
            .is_some_and(|name| name == "Cancel" || name == "Hide the Console"),
        "the focus is on {focused:?}"
    );
}

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;

use super::{Shown, module, page, sent, tab};
use crate::command::{Command, DriverAction, NetworkCommand};

#[test]
fn unloading_a_driver_asks_first_and_keeps_it_on_no() {
    let mut harness = page();
    tab(&mut harness, "Drivers");

    harness.get_by_label("Unload…, e1000e").click();
    harness.run();

    assert!(
        harness
            .query_all_by_label("Unload e1000e?")
            .next()
            .is_some()
    );
    assert_eq!(sent(&harness), []);

    harness.get_by_label("Keep It Loaded").click();
    harness.run();
    assert_eq!(sent(&harness), []);

    harness.get_by_label("Unload…, e1000e").click();
    harness.run();
    harness.get_by_label("Unload").click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(NetworkCommand::LoadDriver {
            module: module("e1000e"),
            action: DriverAction::Unload,
        })]
    );
}

#[test]
fn without_network_manager_no_driver_is_loaded_or_unloaded() {
    let mut drivers_only = toolbox_state::Snapshot::default();
    drivers_only.insert(super::facts());
    let mut harness = crate::testing::PageFixture {
        snapshot: std::sync::Arc::new(drivers_only),
        ..crate::testing::PageFixture::default()
    }
    .harness(super::NetworkPage::default());

    harness.run();
    tab(&mut harness, "Drivers");

    assert!(harness.query_by_label("Showing 3 of 3 drivers").is_some());
    assert!(harness.query_by_label_contains("Unload…").is_none());
    assert!(harness.query_by_label_contains("Load, ").is_none());
}

/// The Drivers tab with the focus on the first row, `e1000e`.
fn on_the_first_row() -> Shown {
    let mut harness = page();
    tab(&mut harness, "Drivers");
    harness
        .get_by_role_and_label(Role::ListItem, "e1000e")
        .focus();
    harness.run();
    harness
}

#[test]
fn space_on_a_focused_driver_presses_its_button() {
    let mut harness = on_the_first_row();

    harness.key_press(Key::Space);
    harness.run();
    harness.get_by_label("Keep It Loaded").click();
    harness.run();
    assert_eq!(sent(&harness), []);

    harness
        .get_by_role_and_label(Role::ListItem, "e1000e")
        .focus();
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::Space);
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(NetworkCommand::LoadDriver {
            module: module("iwlwifi"),
            action: DriverAction::Load,
        })]
    );
}

#[test]
fn a_click_beside_the_button_of_a_driver_presses_nothing() {
    let mut harness = on_the_first_row();

    let row = harness
        .get_by_role_and_label(Role::ListItem, "e1000e")
        .rect();

    let empty = row.center();
    harness.drag_at(empty);
    harness.drop_at(empty);
    harness.run();

    assert!(harness.query_by_label("Keep It Loaded").is_none());
    assert_eq!(sent(&harness), []);
}

#[test]
fn space_on_a_focused_driver_waits_while_a_plan_runs() {
    let mut harness = on_the_first_row();
    harness.state_mut().fixture.busy = true;
    harness.run();

    harness.key_press(Key::Space);
    harness.run();

    assert!(harness.query_by_label("Keep It Loaded").is_none());
}

#[test]
fn the_menu_key_on_a_focused_driver_opens_its_menu() {
    let mut harness = on_the_first_row();

    harness.key_press(Key::Menu);
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Queue Blacklist")
        .click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(NetworkCommand::Blacklist {
            module: module("e1000e"),
            on: toolbox_plan::Toggle::On,
        })]
    );
}

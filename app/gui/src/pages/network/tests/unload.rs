use egui_kittest::kittest::Queryable as _;

use super::{module, page, sent, tab};
use crate::command::{Command, DriverAction, NetworkCommand};

#[test]
fn unloading_a_driver_asks_first_and_keeps_it_on_no() {
    let mut harness = page();
    tab(&mut harness, "Drivers");

    harness.get_by_label("Unload…").click();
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

    harness.get_by_label("Unload…").click();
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
    assert!(harness.query_by_label("Unload…").is_none());
    assert!(harness.query_by_label("Load").is_none());
}

use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_plan::UnitName;
use toolbox_state::Snapshot;
use toolbox_state::services::{ActiveState, FileState, UnitInfo};

use super::{NetworkPage, Shown, facts, network};
use crate::page_service::Services;
use crate::testing::PageFixture;
use crate::units::{UnitListing, UnitLists, Units};

fn network_manager() -> UnitInfo {
    UnitInfo {
        name: UnitName::new("NetworkManager.service").unwrap(),
        description: toolbox_text::plain("Network Manager"),
        active: ActiveState::Active,
        sub_state: "running".to_owned(),
        file_state: FileState::Enabled,
        reload: toolbox_state::services::Reload::Unknown,
        file: None,
    }
}

/// The Status tab on a system whose only unit is `unit`.
fn listing(unit: UnitInfo, snapshot: Snapshot) -> Shown {
    let mut harness = PageFixture {
        snapshot: Arc::new(snapshot),
        services: Services {
            network: network(),
            units: Units::showing(UnitLists {
                system: UnitListing::Loaded(Arc::new(vec![unit])),
                ..UnitLists::default()
            }),
            ..Services::default()
        },
        ..PageFixture::default()
    }
    .harness(NetworkPage::default());

    harness.run();
    harness
}

#[test]
fn a_service_state_is_a_dot_beside_the_name_as_on_services() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(facts());
    let harness = listing(network_manager(), snapshot);
    let name = harness
        .get_by_role_and_label(Role::Label, "NetworkManager")
        .rect();

    let state = harness.get_by_label("Running").rect();

    assert!(
        state.left() > name.right() && (state.center().y - name.center().y).abs() < 2.0,
        "Running at {state:?} is not beside the name at {name:?}"
    );
    let dot = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Circle(circle)
            if state.y_range().contains(circle.center.y) && circle.center.x <= state.left() + 8.0)
    });

    assert!(dot, "no dot before Running");
}

#[test]
fn a_service_that_is_not_installed_is_not_listed() {
    let harness = listing(network_manager(), Snapshot::default());

    assert!(
        harness.query_by_label("NetworkManager").is_some(),
        "the installed unit is not listed"
    );
    assert!(harness.query_by_label("ConnMan").is_none());
    assert!(harness.query_by_label("Not installed").is_none());
}

#[test]
fn the_start_button_names_its_service() {
    let stopped = UnitInfo {
        name: UnitName::new("bluetooth.service").unwrap(),
        active: ActiveState::Inactive,
        ..network_manager()
    };

    let harness = listing(stopped, Snapshot::default());

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Start, Bluetooth")
            .is_some()
    );
}

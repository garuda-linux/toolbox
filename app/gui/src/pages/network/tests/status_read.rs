use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_state::network::{Connectivity, Radio, RadioAccess, RadioKind};

use super::{Shown, network, page_showing, sent};
use crate::command::{Command, NetworkCommand};
use crate::network::{Address, Network, StatusRead};
use crate::read::Read;

const UNREAD: &str = "The radios of this system could not be read.";

fn assert_no_radio_is_called_missing(harness: &Shown) {
    for missing in [
        "No Wi-Fi adapter found",
        "No Bluetooth adapter found",
        "No radio to switch off",
    ] {
        assert!(harness.query_by_label(missing).is_none(), "{missing}");
    }
}

fn showing(change: impl FnOnce(&mut StatusRead)) -> Network {
    let mut status = network().status().cloned().unwrap();
    change(&mut status);
    Network::showing(
        Some(status),
        Some(Connectivity::Full),
        None,
        Address::NotAsked,
    )
}

#[test]
fn a_route_that_could_not_be_read_is_not_known_not_absent() {
    let harness = page_showing(showing(|status| status.route = Read::Failed));

    assert!(harness.query_all_by_label("Not known").next().is_some());
    assert!(harness.query_by_label("Not available").is_none());
}

/// A container shows the blocked radios of its host and no `/dev/rfkill`.
#[test]
fn without_the_radio_device_airplane_mode_does_not_claim_on() {
    let harness = page_showing(showing(|status| {
        status.access = RadioAccess::Missing;
        status.radios = Read::Known(vec![Radio {
            kind: Some(RadioKind::Wifi),
            soft: true,
            hard: false,
        }]);
    }));

    let airplane = harness.get_by_role_and_label(Role::CheckBox, "Airplane mode");
    assert_ne!(
        airplane.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
}

#[test]
fn without_the_radio_device_a_switch_does_not_claim_on() {
    let harness = page_showing(showing(|status| status.access = RadioAccess::Missing));

    let wifi: Vec<_> = harness.query_all_by_label("Wi-Fi").collect();
    assert!(!wifi.is_empty(), "no Wi-Fi switch is shown");
    assert!(
        wifi.iter()
            .all(|node| node.accesskit_node().toggled() != Some(egui::accesskit::Toggled::True)),
        "Wi-Fi claims to be on"
    );
    assert!(
        harness
            .query_all_by_label("State not known")
            .next()
            .is_some()
    );
}

#[test]
fn radios_still_being_read_are_not_called_missing() {
    let network = Network::showing(None, None, None, Address::NotAsked);
    let harness = page_showing(network);

    assert_no_radio_is_called_missing(&harness);
    assert!(harness.query_by_label(UNREAD).is_none());

    // The router and the interface wait too.
    assert_eq!(harness.query_all_by_label("Reading…").count(), 5);
}

#[test]
fn radios_that_could_not_be_read_say_so_and_are_read_again() {
    for radios in [Read::Failed, Read::Unavailable] {
        let mut harness = page_showing(showing(|status| status.radios = radios));

        assert_no_radio_is_called_missing(&harness);
        assert_eq!(harness.query_all_by_label("Not known").count(), 3);

        let said = harness.get_by_label(UNREAD).rect();
        harness
            .query_all_by_role_and_label(Role::Button, "Read Again")
            .find(|button| button.rect().y_range().contains(said.center().y))
            .expect("Read Again beside the banner's text")
            .click();
        harness.run();

        assert_eq!(sent(&harness), [Command::from(NetworkCommand::Refresh)]);
    }
}

#[test]
fn unread_radios_look_as_designed() {
    let mut harness = page_showing(showing(|status| status.radios = Read::Failed));
    harness.snapshot("network/radios_unread_dark");
}

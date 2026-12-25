use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_services::dry_run::samples;
use toolbox_state::network::Connectivity;

use super::{Shown, network, page_showing};
use crate::network::{Address, Network};
use crate::read::Read;

fn without_radios() -> Network {
    let mut status = network().status().cloned().unwrap();
    status.radios = Read::Known(Vec::new());
    Network::showing(
        Some(status),
        Some(Connectivity::Full),
        None,
        Address::NotAsked,
    )
}

#[test]
fn an_absent_radio_says_so_without_a_dead_switch() {
    let harness = page_showing(network());

    assert!(
        harness
            .query_by_role_and_label(Role::CheckBox, "Bluetooth")
            .is_none()
    );
    assert!(
        harness
            .query_by_label("No Bluetooth adapter found")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::CheckBox, "Wi-Fi")
            .is_some()
    );
}

#[test]
fn without_any_radio_flight_mode_has_no_switch() {
    let harness = page_showing(without_radios());

    assert!(
        harness
            .query_by_role_and_label(Role::CheckBox, "Airplane mode")
            .is_none()
    );
    assert!(harness.query_by_label("No radio to switch off").is_some());
}

fn assert_wifi_keeps_the_focus(harness: &mut Shown, after: Network) {
    harness
        .get_by_role_and_label(Role::CheckBox, "Wi-Fi")
        .focus();
    harness.run();

    harness.state_mut().fixture.services.network = after;
    harness.run();

    assert!(
        harness
            .get_by_role_and_label(Role::CheckBox, "Wi-Fi")
            .accesskit_node()
            .is_focused(),
        "the Wi-Fi switch lost the focus"
    );
}

#[test]
fn the_wifi_switch_keeps_the_focus_as_the_wifi_card_goes_and_comes_back() {
    let mut harness = page_showing(network().with_interfaces(samples::cards()));

    let without_wifi = network().with_interfaces(vec![samples::ethernet()]);
    assert_wifi_keeps_the_focus(&mut harness, without_wifi);
    assert_wifi_keeps_the_focus(&mut harness, network().with_interfaces(Vec::new()));
    assert_wifi_keeps_the_focus(&mut harness, network());
    assert_wifi_keeps_the_focus(&mut harness, network().with_failed_interfaces());
    assert_wifi_keeps_the_focus(&mut harness, network().with_interfaces(samples::cards()));
}

#[test]
fn a_switch_that_failed_keeps_the_focus_under_its_banner() {
    let mut harness = page_showing(network());

    assert_wifi_keeps_the_focus(&mut harness, network().with_failed_switch());
    assert!(
        harness
            .query_by_label_contains("The radio could not be switched.")
            .is_some()
    );
    assert_wifi_keeps_the_focus(&mut harness, network());
}

//! `network radio`: a change at once through rfkill, shown, asked and
//! dry-run as every change is.

use std::sync::Arc;

use parking_lot::Mutex;
use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, OnOff, Radio, RadioArgs};
use toolbox_services::dry_run::DryRunActions;
use toolbox_state::network::{Connectivity, RadioAccess, RadioSwitch, RadioTarget};
use toolbox_system::{Cards, Checked, ConnectivityCheck, NetworkActions, ProbeError};

use super::super::radio::label;
use super::super::{Rfkill, radio};
use crate::out::{Json, Out, OutputSettings};
use crate::testing::terminal;

/// Radios the session may switch, each switch remembered.
#[derive(Default)]
struct Remembered(Mutex<Vec<(RadioTarget, RadioSwitch)>>);

impl NetworkActions for Remembered {
    fn connectivity(&self, _check: ConnectivityCheck) -> Checked {
        Box::pin(async { Connectivity::Full })
    }

    fn interface_cards(&self) -> Cards {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn set_radio(&self, target: RadioTarget, switch: RadioSwitch) -> Result<(), ProbeError> {
        self.0.lock().push((target, switch));
        Ok(())
    }
}

fn switched(
    radio_args: &RadioArgs,
    answers: &[&'static str],
    json: Json,
) -> (Exit, String, Vec<(RadioTarget, RadioSwitch)>) {
    let switches = Arc::new(Remembered::default());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut sink = Vec::new();
    let settings = OutputSettings {
        json,
        ..OutputSettings::default()
    };

    let exit = radio(
        radio_args,
        &Rfkill {
            access: RadioAccess::Allowed,
            actions: Arc::<Remembered>::clone(&switches),
        },
        &mut terminal(answers),
        runtime.handle(),
        &mut Out::new(&mut sink, settings),
    );

    let calls = switches.0.lock().clone();
    (exit, String::from_utf8(sink).unwrap(), calls)
}

fn wifi_off(confirm: Confirm) -> RadioArgs {
    RadioArgs {
        radio: Radio::Wifi,
        state: OnOff::Off,
        confirm,
    }
}

#[test]
fn a_dry_run_shows_the_switch_and_leaves_the_radio() {
    let dry_run = Confirm {
        dry_run: true,
        ..Confirm::default()
    };

    let (exit, out, calls) = switched(&wifi_off(dry_run), &[], Json::Off);

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        out,
        "◆ Plan · 1 step\n└─ Turn off Wi-Fi\n   rfkill block wifi\n\nhint: run it without --dry-run to carry it out\n"
    );
    assert_eq!(calls, []);
}

#[test]
fn a_dry_run_under_json_prints_the_plan_line_alone() {
    let dry_run = Confirm {
        dry_run: true,
        json: true,
        ..Confirm::default()
    };

    let (exit, out, calls) = switched(&wifi_off(dry_run), &[], Json::Lines);

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        out,
        "{\"schema\":1,\"event\":\"plan\",\"steps\":[{\"step\":1,\"command\":[\"rfkill block wifi\"]}]}\n"
    );
    assert_eq!(calls, []);
}

#[test]
fn the_switch_asks_first() {
    let (declined, _, untouched) = switched(&wifi_off(Confirm::default()), &["n"], Json::Off);
    let (agreed, _, calls) = switched(&wifi_off(Confirm::default()), &["y"], Json::Off);

    assert_eq!(declined, Exit::Declined);
    assert_eq!(untouched, []);
    assert_eq!(agreed, Exit::Success);
    assert_eq!(calls, [(RadioTarget::Wifi, RadioSwitch::Block)]);
}

#[test]
fn yes_under_json_switches_and_ends_with_done() {
    let yes = Confirm {
        yes: true,
        json: true,
        ..Confirm::default()
    };

    let flight_on = RadioArgs {
        radio: Radio::Flight,
        state: OnOff::On,
        confirm: yes,
    };

    let (exit, out, calls) = switched(&flight_on, &[], Json::Lines);

    assert_eq!(exit, Exit::Success);
    assert!(
        out.ends_with("{\"schema\":1,\"event\":\"done\",\"ok\":true}\n"),
        "{out}"
    );
    assert_eq!(calls, [(RadioTarget::All, RadioSwitch::Block)]);
}

#[test]
fn each_switch_is_labelled_by_what_it_turns_on_or_off() {
    assert_eq!(
        label(RadioTarget::Wifi, RadioSwitch::Unblock),
        "Turn on Wi-Fi"
    );
    assert_eq!(
        label(RadioTarget::Bluetooth, RadioSwitch::Block),
        "Turn off Bluetooth"
    );
    assert_eq!(
        label(RadioTarget::All, RadioSwitch::Block),
        "Turn on airplane mode"
    );
    assert_eq!(
        label(RadioTarget::All, RadioSwitch::Unblock),
        "Turn off airplane mode"
    );
}

#[test]
fn the_switch_asks_as_every_change_does() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut heard = terminal(&["n"]);
    let mut sink = Vec::new();

    radio(
        &wifi_off(Confirm::default()),
        &Rfkill {
            access: RadioAccess::Allowed,
            actions: Arc::new(DryRunActions),
        },
        &mut heard,
        runtime.handle(),
        &mut Out::new(&mut sink, OutputSettings::default()),
    );

    assert_eq!(heard.asked(), ["◇ Run it? [y/N] "]);
}

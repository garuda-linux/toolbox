//! `network radio`: a change at once through rfkill, shown, asked and
//! dry-run as every change is.

use std::sync::Arc;

use parking_lot::Mutex;
use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, OnOff, Radio, RadioArgs};
use toolbox_cli::confirm::Prompt;
use toolbox_plan::protocol::Mode;
use toolbox_services::dry_run::DryRunActions;
use toolbox_state::network::hardware::Device;
use toolbox_state::network::{DefaultRoute, RadioAccess, RadioSwitch, RadioTarget};
use toolbox_system::{NetworkSource, ProbeError};

use super::super::radio::label;
use super::super::{Rfkill, radio};
use crate::out::{Json, Out, OutputSettings};
use crate::ports;

/// Radios the session may switch, each switch remembered.
#[derive(Default)]
struct Remembered(Mutex<Vec<(RadioTarget, RadioSwitch)>>);

impl NetworkSource for Remembered {
    fn default_route(&self) -> Result<DefaultRoute, ProbeError> {
        Err(ProbeError::Unavailable)
    }

    fn radios(&self) -> Result<Vec<toolbox_state::network::Radio>, ProbeError> {
        Ok(Vec::new())
    }

    fn radio_access(&self) -> RadioAccess {
        RadioAccess::Allowed
    }

    fn set_radio(&self, target: RadioTarget, switch: RadioSwitch) -> Result<(), ProbeError> {
        self.0.lock().push((target, switch));
        Ok(())
    }

    fn pci_devices(&self) -> Result<Vec<Device>, ProbeError> {
        Err(ProbeError::Unavailable)
    }

    fn usb_devices(&self) -> Result<Vec<Device>, ProbeError> {
        Err(ProbeError::Unavailable)
    }
}

/// Remembers each question it was asked, and declines.
#[derive(Default)]
struct Heard(Vec<String>);

pub(super) struct Answer(pub(super) &'static str);

impl Prompt for Heard {
    fn is_terminal(&self) -> bool {
        true
    }

    fn ask(&mut self, question: &str) -> Option<String> {
        self.0.push(question.to_owned());
        Some("n".to_owned())
    }
}

impl Prompt for Answer {
    fn is_terminal(&self) -> bool {
        true
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        Some(self.0.to_owned())
    }
}

fn switched_in(
    mode: Mode,
    radio_args: &RadioArgs,
    answer: &'static str,
    json: Json,
) -> (Exit, String, Vec<(RadioTarget, RadioSwitch)>) {
    let source = Arc::new(Remembered::default());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut sink = Vec::new();
    let settings = OutputSettings {
        json,
        ..OutputSettings::default()
    };

    let shared: Arc<dyn NetworkSource> = Arc::<Remembered>::clone(&source);
    let exit = radio(
        radio_args,
        &Rfkill {
            access: source.radio_access(),
            actions: ports::radios(mode, shared),
        },
        &mut Answer(answer),
        runtime.handle(),
        &mut Out::new(&mut sink, settings),
    );

    let calls = source.0.lock().clone();
    (exit, String::from_utf8(sink).unwrap(), calls)
}

fn switched(
    radio_args: &RadioArgs,
    answer: &'static str,
    json: Json,
) -> (Exit, String, Vec<(RadioTarget, RadioSwitch)>) {
    switched_in(Mode::Run, radio_args, answer, json)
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

    let (exit, out, calls) = switched(&wifi_off(dry_run), "y", Json::Off);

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

    let (exit, out, calls) = switched(&wifi_off(dry_run), "y", Json::Lines);

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        out,
        "{\"schema\":1,\"event\":\"plan\",\"steps\":[{\"step\":1,\"command\":[\"rfkill block wifi\"]}]}\n"
    );
    assert_eq!(calls, []);
}

/// `GARUDA_TOOLBOX_HELPER=dry-run` alone, as the window under test runs.
#[test]
fn the_dry_run_mode_reaches_no_radio() {
    let (exit, _, calls) = switched_in(Mode::DryRun, &wifi_off(Confirm::default()), "y", Json::Off);

    assert_eq!(exit, Exit::Success);
    assert_eq!(calls, []);
}

#[test]
fn the_switch_asks_first() {
    let (declined, _, untouched) = switched(&wifi_off(Confirm::default()), "n", Json::Off);
    let (agreed, _, calls) = switched(&wifi_off(Confirm::default()), "y", Json::Off);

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

    let (exit, out, calls) = switched(&flight_on, "n", Json::Lines);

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
    let mut heard = Heard::default();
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

    assert_eq!(heard.0, ["◇ Run it? [y/N] "]);
}

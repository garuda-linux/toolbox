//! The radios of `network status`: which are on, and when that is not
//! known.

use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::output::Mark;
use toolbox_plan::Toggle;
use toolbox_services::dry_run::DryRunActions;
use toolbox_state::network::hardware::Device;
use toolbox_state::network::{
    DefaultRoute, Radio, RadioAccess, RadioKind, RadioSwitch, RadioTarget,
};
use toolbox_system::{NetworkSource, ProbeError};

use super::super::{Rfkill, StatusView, radio, radio_listing, view};
use super::radio_switch;
use crate::out::{Out, OutputSettings};

struct Radios(Vec<Radio>, RadioAccess);

impl NetworkSource for Radios {
    fn default_route(&self) -> Result<DefaultRoute, ProbeError> {
        Err(ProbeError::fake("no route table"))
    }

    fn radios(&self) -> Result<Vec<Radio>, ProbeError> {
        Ok(self.0.clone())
    }

    fn radio_access(&self) -> RadioAccess {
        self.1
    }

    fn set_radio(&self, _target: RadioTarget, _switch: RadioSwitch) -> Result<(), ProbeError> {
        Err(ProbeError::Unavailable)
    }

    fn pci_devices(&self) -> Result<Vec<Device>, ProbeError> {
        Err(ProbeError::Unavailable)
    }

    fn usb_devices(&self) -> Result<Vec<Device>, ProbeError> {
        Err(ProbeError::Unavailable)
    }
}

#[test]
fn the_radios_are_a_marked_list() {
    let view = StatusView {
        wifi: Some(Toggle::On),
        bluetooth: Some(Toggle::Off),
        flight_mode: Some(Toggle::Off),
        ..StatusView::default()
    };

    let listing = radio_listing(&view);
    let marks: Vec<Mark> = listing.rows.iter().map(|shown| shown.mark).collect();

    assert_eq!(marks, [Mark::On, Mark::Off, Mark::Off]);
    assert_eq!(listing.summary.as_deref(), Some("1 on"));
}

#[test]
fn airplane_mode_is_no_radio_that_is_on() {
    let view = StatusView {
        wifi: Some(Toggle::Off),
        flight_mode: Some(Toggle::On),
        ..StatusView::default()
    };

    assert_eq!(radio_listing(&view).summary.as_deref(), Some("0 on"));
}

/// A container shows the blocked radios of its host and no `/dev/rfkill`.
#[test]
fn radios_without_their_device_are_unknown() {
    let blocked = Radio {
        kind: Some(RadioKind::Bluetooth),
        soft: true,
        hard: false,
    };

    let view = view(&Radios(vec![blocked], RadioAccess::Missing));
    assert_eq!(view.bluetooth, None);
    assert_eq!(view.flight_mode, None);

    let listing = radio_listing(&view);
    assert!(listing.rows.iter().all(|row| row.mark == Mark::Unknown));
    assert_eq!(listing.summary, None);
}

/// Flight mode and the switch states follow the core, which counts only
/// the Wi-Fi and Bluetooth radios the page shows.
#[test]
fn flight_mode_ignores_a_radio_of_no_shown_kind() {
    let source = Radios(
        vec![
            Radio {
                kind: Some(RadioKind::Wifi),
                soft: true,
                hard: false,
            },
            Radio {
                kind: None,
                soft: false,
                hard: false,
            },
        ],
        RadioAccess::Allowed,
    );

    assert_eq!(view(&source).flight_mode, Some(Toggle::On));
}

#[test]
fn wifi_is_on_unless_every_wifi_radio_is_blocked() {
    let source = Radios(
        vec![
            Radio {
                kind: Some(RadioKind::Wifi),
                soft: true,
                hard: false,
            },
            Radio {
                kind: Some(RadioKind::Wifi),
                soft: false,
                hard: false,
            },
        ],
        RadioAccess::Allowed,
    );

    assert_eq!(view(&source).wifi, Some(Toggle::On));
}

/// The page greys the switches out without access, so rfkill never fails
/// on it.
#[test]
fn a_radio_without_access_to_its_switch_is_refused_before_rfkill() {
    let mut out = Vec::new();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let args = toolbox_cli::args::RadioArgs {
        radio: toolbox_cli::args::Radio::Wifi,
        state: toolbox_cli::args::OnOff::Off,
        confirm: Confirm::default(),
    };

    let exit = radio(
        &args,
        &Rfkill {
            access: RadioAccess::Missing,
            actions: std::sync::Arc::new(DryRunActions),
        },
        &mut radio_switch::Answer("y"),
        runtime.handle(),
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    assert_eq!(exit, Exit::Unavailable);
}

mod json;
mod radio_switch;
mod services;
mod switching;

use core::net::IpAddr;

use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, ModuleArgs, Read};
use toolbox_plan::{HostName, KernelModule, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::network::hardware::Device;
use toolbox_state::network::{
    DefaultRoute, InterfaceCard, Link, Radio, RadioAccess, RadioKind, RadioSwitch, RadioTarget,
    Signal, Subnet,
};
use toolbox_system::{NetworkSource, ProbeError};

use super::interfaces::{interface_views, signal_text};
use super::{Unread, address_shown, blacklist, ping, radio, status, traceroute, view};
use crate::out::{Out, OutputSettings};

struct Broken;

impl NetworkSource for Broken {
    fn default_route(&self) -> Result<DefaultRoute, ProbeError> {
        Err(ProbeError::fake("no route table"))
    }

    fn radios(&self) -> Result<Vec<Radio>, ProbeError> {
        Err(ProbeError::fake("rfkill refused"))
    }

    fn radio_access(&self) -> RadioAccess {
        RadioAccess::Missing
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

struct NoRoute;

impl NetworkSource for NoRoute {
    fn default_route(&self) -> Result<DefaultRoute, ProbeError> {
        Err(ProbeError::fake("no route table"))
    }

    fn radios(&self) -> Result<Vec<Radio>, ProbeError> {
        Ok(Vec::new())
    }

    fn radio_access(&self) -> RadioAccess {
        RadioAccess::Missing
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

struct Radios(Vec<Radio>);

impl NetworkSource for Radios {
    fn default_route(&self) -> Result<DefaultRoute, ProbeError> {
        Err(ProbeError::fake("no route table"))
    }

    fn radios(&self) -> Result<Vec<Radio>, ProbeError> {
        Ok(self.0.clone())
    }

    fn radio_access(&self) -> RadioAccess {
        RadioAccess::Missing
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

fn host() -> HostName {
    HostName::new("garudalinux.org").unwrap()
}

#[test]
fn a_ping_takes_the_page_s_bounds() {
    ping(host(), 4, 5).unwrap();
    let count = ping(host(), 0, 5).unwrap_err();
    assert_eq!(count.exit(), Exit::PageRule);
    assert!(count.message().contains("count"), "{}", count.message());

    let timeout = ping(host(), 4, 600).unwrap_err();
    assert_eq!(timeout.exit(), Exit::PageRule);
    assert!(
        timeout.message().contains("timeout"),
        "{}",
        timeout.message()
    );
}

#[test]
fn a_trace_is_one_step() {
    let plan = traceroute(host(), 30).unwrap();
    assert_eq!(plan.steps().len(), 1);
}

#[test]
fn without_the_drivers_read_nothing_is_blacklisted() {
    let args = ModuleArgs {
        module: "r8169".parse().unwrap(),
        confirm: Confirm::default(),
    };

    let refused = blacklist(&args, Toggle::On, &Snapshot::default()).unwrap_err();
    assert_eq!(
        refused.message(),
        "the drivers of this system could not be read"
    );
    assert_eq!(refused.exit(), Exit::Unavailable);
}

#[test]
fn a_failed_read_is_no_missing_router_and_ends_as_a_failure() {
    let unread: Vec<Unread> = view(&Broken).unread.iter().map(|(what, _)| *what).collect();
    assert_eq!(unread, [Unread::Router, Unread::Radios]);

    let mut out = Vec::new();
    let exit = status(
        Read { json: false },
        &Broken,
        || Ok(Vec::new()),
        || Ok(Vec::new()),
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    let text = String::from_utf8(out).unwrap();

    assert_eq!(exit, Exit::Failure);
    assert!(text.contains("router     not read\n"), "{text}");
    assert!(!text.contains("error:"), "{text}");
}

#[test]
fn drivers_are_on_unless_blacklisted() {
    use toolbox_cli::output::Mark;

    use super::{DriverLine, driver_listing};

    let line = |module: &str, loaded, blacklisted| DriverLine {
        module: KernelModule::new(module).unwrap(),
        category: "ethernet",
        loaded,
        blacklisted,
    };

    let rows = [line("r8169", true, false), line("e1000", false, true)];
    let listing = driver_listing(&rows.iter().collect::<Vec<_>>());
    let marks: Vec<Mark> = listing.rows.iter().map(|shown| shown.mark).collect();

    assert_eq!(marks, [Mark::On, Mark::Off]);
    assert_eq!(
        listing.summary.as_deref(),
        Some("2, 1 loaded, 1 blacklisted")
    );
    assert!(listing.hint.unwrap().contains("network drivers blacklist"));
}

#[test]
fn the_radios_are_a_marked_list() {
    use toolbox_cli::output::Mark;

    use super::{StatusView, radio_listing};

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
fn a_failed_read_keeps_the_program_s_words_out_of_the_output() {
    let mut out = Vec::new();
    status(
        Read { json: false },
        &Broken,
        || Ok(Vec::new()),
        || Ok(Vec::new()),
        &mut Out::new(&mut out, OutputSettings::default()),
    );
    let text = String::from_utf8(out).unwrap();

    assert!(!text.contains("rfkill refused"), "{text}");
    assert!(!text.contains("error:"), "{text}");
}

#[test]
fn an_unread_router_is_not_none_and_leaves_no_gap_for_its_error() {
    let mut out = Vec::new();
    status(
        Read { json: false },
        &NoRoute,
        || Ok(Vec::new()),
        || Ok(Vec::new()),
        &mut Out::new(&mut out, OutputSettings::default()),
    );
    let text = String::from_utf8(out).unwrap();

    assert!(text.contains("router     not read\n"), "{text}");
    assert!(!text.contains("\n\n\n"), "{text}");
    assert!(!text.contains("error:"), "{text}");
}

#[test]
fn json_stays_json_when_a_read_fails() {
    let mut out = Vec::new();
    status(
        Read { json: true },
        &Broken,
        || Ok(Vec::new()),
        || Ok(Vec::new()),
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    serde_json::from_slice::<serde_json::Value>(&out).unwrap();
}

#[test]
fn a_card_keeps_its_addresses_and_its_link_as_plain_values() {
    let card = InterfaceCard {
        connection: toolbox_text::plain("network-3"),
        interface: toolbox_text::plain("wlan0"),
        mac: Some(toolbox_plan::MacAddress::new("52:54:00:00:00:07").unwrap()),
        ipv4: vec![Subnet {
            address: IpAddr::from([192, 168, 178, 30]),
            prefix: 24,
        }],
        ipv6: Vec::new(),
        dns: vec![IpAddr::from([192, 168, 178, 1])],
        link: Link::Wireless {
            ssid: Some(toolbox_text::plain("network-3")),
            signal: Some(Signal { percent: 57 }),
        },
    };

    let views = interface_views(&[card]);

    assert_eq!(views.len(), 1);
    assert_eq!(views[0].ipv4, ["192.168.178.30/24"]);
    assert_eq!(views[0].dns, ["192.168.178.1"]);
    assert_eq!(views[0].ssid.as_deref(), Some("network-3"));
    assert_eq!(views[0].signal, Some(57));
    assert_eq!(views[0].speed, None);

    let json = serde_json::to_value(&views[0]).unwrap();
    assert_eq!(json["connection"], "network-3");
    assert_eq!(json["ssid"], "network-3");
}

#[test]
fn the_signal_word_follows_the_bars_of_nmcli() {
    assert_eq!(signal_text(90), "Excellent (90 %)");
    assert_eq!(signal_text(57), "Good (57 %)");
    assert_eq!(signal_text(40), "Fair (40 %)");
    assert_eq!(signal_text(10), "Weak (10 %)");
}

/// A named field tells a script what the value is, as every other read
/// does.
#[test]
fn the_public_address_is_an_object_under_json() {
    let address = IpAddr::from([192, 0, 2, 1]);

    assert_eq!(
        address_shown(address, true),
        "{\n  \"schema\": 1,\n  \"address\": \"192.0.2.1\"\n}\n"
    );
    assert_eq!(address_shown(address, false), "192.0.2.1\n");
}

/// Flight mode and the switch states follow the core, which counts only
/// the Wi-Fi and Bluetooth radios the page shows.
#[test]
fn flight_mode_ignores_a_radio_of_no_shown_kind() {
    let source = Radios(vec![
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
    ]);

    assert_eq!(view(&source).flight_mode, Some(Toggle::On));
}

#[test]
fn wifi_is_on_unless_every_wifi_radio_is_blocked() {
    let source = Radios(vec![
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
    ]);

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
        std::sync::Arc::new(Radios(Vec::new())),
        &mut radio_switch::Answer("y"),
        runtime.handle(),
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    assert_eq!(exit, Exit::Unavailable);
}

#[test]
fn one_empty_line_stands_before_each_connection() {
    let card = InterfaceCard {
        connection: toolbox_text::plain("Wired connection 1"),
        interface: toolbox_text::plain("enp1s0"),
        mac: None,
        ipv4: Vec::new(),
        ipv6: Vec::new(),
        dns: Vec::new(),
        link: Link::Wired { speed: Some(1000) },
    };

    let mut out = Vec::new();
    status(
        Read { json: false },
        &NoRoute,
        || Ok(interface_views(&[card])),
        || Ok(Vec::new()),
        &mut Out::new(&mut out, OutputSettings::default()),
    );
    let text = String::from_utf8(out).unwrap();

    assert!(text.contains("enp1s0"), "{text}");
    assert!(!text.contains("\n\n\n"), "{text}");
}

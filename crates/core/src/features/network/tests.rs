mod blacklist;
mod drivers;
mod hardware;
mod switching;

use core::net::IpAddr;

use toolbox_plan::{HopLimit, HostName, PingCount, PingTimeout, PlannedAction, Toggle};
use toolbox_state::network::{
    Connectivity, Radio, RadioKind, RadioSummary, RadioSwitch, RadioTarget, public_address,
    rfkill_arguments,
};
use toolbox_state::parts::InstalledPackages;
use toolbox_state::services::{ActiveState, FileState};
use toolbox_state::testing::services::unit;

use super::{
    HOTSPOT_PACKAGE, NetworkUnit, PackageState, ServiceState, flight_mode, package_state,
    plan_ping, plan_start, plan_traceroute, radio_summary, service_rows,
};
use crate::domains::Packages;
use crate::test_support::{commands, packages};
use crate::{ChangeSet, Snapshot};

#[derive(Clone, Copy)]
enum Block {
    None,
    Soft,
    Hard,
}

fn radio(kind: Option<RadioKind>, block: Block) -> Radio {
    Radio {
        kind,
        soft: matches!(block, Block::Soft),
        hard: matches!(block, Block::Hard),
    }
}

fn installed(names: &[&str]) -> Snapshot {
    let mut snapshot = Snapshot::default();

    snapshot.insert(InstalledPackages(packages(names)));
    snapshot
}

#[test]
fn connectivity_follows_network_managers_codes() {
    let states: Vec<Connectivity> = (0_u32..=5).map(Connectivity::from).collect();

    assert_eq!(
        states,
        [
            Connectivity::Unknown,
            Connectivity::None,
            Connectivity::Portal,
            Connectivity::Limited,
            Connectivity::Full,
            Connectivity::Unknown
        ]
    );
}

#[test]
fn a_kind_is_blocked_when_each_of_its_radios_is() {
    let radios = [
        radio(Some(RadioKind::Wifi), Block::Soft),
        radio(Some(RadioKind::Wifi), Block::None),
        radio(Some(RadioKind::Bluetooth), Block::Hard),
    ];

    assert_eq!(
        radio_summary(&radios, RadioKind::Wifi),
        Some(RadioSummary {
            blocked: false,
            hard: false
        })
    );
    assert_eq!(
        radio_summary(&radios, RadioKind::Bluetooth),
        Some(RadioSummary {
            blocked: true,
            hard: true
        })
    );
    assert_eq!(radio_summary(&radios[..2], RadioKind::Bluetooth), None);
}

#[test]
fn flight_mode_needs_every_shown_radio_blocked() {
    let wifi_off = radio(Some(RadioKind::Wifi), Block::Soft);
    let bluetooth_on = radio(Some(RadioKind::Bluetooth), Block::None);
    let bluetooth_off = radio(Some(RadioKind::Bluetooth), Block::Soft);
    let nfc_on = radio(None, Block::None);

    assert!(!flight_mode(&[]));
    assert!(!flight_mode(core::slice::from_ref(&nfc_on)));
    assert!(!flight_mode(&[wifi_off.clone(), bluetooth_on]));
    assert!(flight_mode(&[wifi_off, bluetooth_off, nfc_on]));
}

#[test]
fn the_kernel_names_wifi_wlan() {
    assert_eq!(RadioKind::from_sysfs("wlan\n"), Some(RadioKind::Wifi));
    assert_eq!(
        RadioKind::from_sysfs("bluetooth"),
        Some(RadioKind::Bluetooth)
    );
    assert_eq!(RadioKind::from_sysfs("nfc"), None);
}

#[test]
fn rfkill_gets_two_fixed_words() {
    assert_eq!(
        rfkill_arguments(RadioTarget::Wifi, RadioSwitch::Block),
        ["block", "wifi"]
    );
    assert_eq!(
        rfkill_arguments(RadioTarget::Bluetooth, RadioSwitch::Unblock),
        ["unblock", "bluetooth"]
    );
    assert_eq!(
        rfkill_arguments(RadioTarget::All, RadioSwitch::Block),
        ["block", "all"]
    );
}

#[test]
fn installed_services_show_as_systemd_lists_them() {
    let units = [
        unit(
            "NetworkManager.service",
            ActiveState::Active,
            FileState::Enabled,
        ),
        unit(
            "bluetooth.service",
            ActiveState::Inactive,
            FileState::Disabled,
        ),
        // Listed only because something asked for it: no unit file.
        unit("connman.service", ActiveState::Inactive, FileState::Unknown),
        unit(
            NetworkUnit::Geoclue.unit(),
            ActiveState::Inactive,
            FileState::Static,
        ),
        unit("sshd.service", ActiveState::Active, FileState::Enabled),
    ];

    let rows: Vec<(&str, &str, &str)> = service_rows(&units)
        .into_iter()
        .map(|row| {
            (
                row.unit.unit(),
                row.active.into_str(),
                row.file_state.into_str(),
            )
        })
        .collect();

    assert_eq!(
        rows,
        [
            ("NetworkManager.service", "active", "enabled"),
            ("bluetooth.service", "inactive", "disabled"),
            ("geoclue.service", "inactive", "static"),
        ]
    );
}

/// A stopped static unit, such as `geoclue.service`, starts when something asks.
#[test]
fn a_service_shows_one_state_word() {
    let state = |active, file_state| {
        service_rows(&[unit("bluetooth.service", active, file_state)])[0].state()
    };

    assert_eq!(
        state(ActiveState::Active, FileState::Enabled),
        ServiceState::Running
    );
    assert_eq!(
        state(ActiveState::Inactive, FileState::Disabled),
        ServiceState::Stopped
    );
    assert_eq!(
        state(ActiveState::Inactive, FileState::Static),
        ServiceState::OnDemand
    );
    assert_eq!(
        state(ActiveState::Maintenance, FileState::Enabled),
        ServiceState::CleaningUp
    );
    assert_eq!(<&str>::from(ServiceState::OnDemand), "on-demand");
}

#[test]
fn only_the_listed_services_start_from_this_page() {
    assert_eq!(
        commands(&plan_start(NetworkUnit::Bluetooth).unwrap()),
        [
            "systemctl start -- bluetooth.service",
            "systemctl show --property=Id,ActiveState,Type -- bluetooth.service  # again for up to a second, fails when a service failed right after its start"
        ]
    );
    assert!(plan_start(NetworkUnit::Geoclue).is_none());
}

#[test]
fn only_the_ip_element_of_the_answer_is_read() {
    let answer = "<Response>\n  <Ip>203.0.113.7</Ip>\n  <Status>OK</Status>\n  \
                  <CountryCode>DE</CountryCode>\n  <City>Berlin</City>\n</Response>\n";

    assert_eq!(
        public_address(answer),
        Some("203.0.113.7".parse::<IpAddr>().unwrap())
    );
    assert_eq!(
        public_address("<Response><Ip> 2001:db8::7 </Ip></Response>"),
        Some("2001:db8::7".parse::<IpAddr>().unwrap())
    );
}

#[test]
fn an_answer_without_an_address_gives_none() {
    for answer in [
        "",
        "<html><body>502 Bad Gateway</body></html>",
        "<Response><Ip></Ip></Response>",
        "<Response><Ip>not an address</Ip></Response>",
        "<Response><Ip><b>1.2.3.4</b></Ip></Response>",
        "<Response><Ip>1.2.3.4",
        "<Response><ip>1.2.3.4</ip></Response>",
        "<Response><Ip>1.2.3.4 <a href='https://example.org'>x</a></Ip></Response>",
    ] {
        assert_eq!(public_address(answer), None, "{answer}");
    }
}

#[test]
fn ping_and_traceroute_are_user_steps() {
    let host = HostName::new("garudalinux.org").unwrap();
    let ping = plan_ping(
        host.clone(),
        PingCount::new(4).unwrap(),
        PingTimeout::new(5).unwrap(),
    );

    let route = plan_traceroute(host, HopLimit::new(30).unwrap());

    assert_eq!(commands(&ping), ["ping -c 4 -W 5 -- garudalinux.org"]);
    assert_eq!(commands(&route), ["traceroute -m 30 -- garudalinux.org"]);
    assert!(
        ping.steps()
            .iter()
            .chain(route.steps())
            .all(|step| matches!(step.action, PlannedAction::User(_)))
    );
}

#[test]
fn a_tool_is_missing_queued_installed_or_unknown() {
    let snapshot = installed(&["networkmanager"]);
    let mut changes = ChangeSet::default();
    let state = |read: &Snapshot, queued: &ChangeSet| package_state(&HOTSPOT_PACKAGE, read, queued);

    assert_eq!(state(&snapshot, &changes), PackageState::Missing);

    changes.want::<Packages>(HOTSPOT_PACKAGE.clone(), Toggle::On, &snapshot);
    assert_eq!(state(&snapshot, &changes), PackageState::Queued);
    assert_eq!(
        state(&installed(&[HOTSPOT_PACKAGE.as_str()]), &changes),
        PackageState::Installed
    );
    assert_eq!(state(&Snapshot::default(), &changes), PackageState::Unknown);
}

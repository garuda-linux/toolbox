use core::time::Duration;
use std::collections::BTreeSet;
use std::sync::Arc;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use futures_lite::future::Boxed;
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_gui::network::NetworkSetup;
use toolbox_gui::units::{self, UnitList, UnitLister};
use toolbox_gui::{App, DesktopPorts, PagePorts, Setup, SystemPorts, snapshot};
use toolbox_plan::{KernelModule, UnitScope};
use toolbox_services::dry_run::DryRunAddress;
use toolbox_services::queue::Queue;
use toolbox_state::Snapshot;
use toolbox_state::network::drivers::{BlacklistEntry, Category, ModuleFacts, NetworkModule};
use toolbox_state::network::hardware::{Device, pci_devices};
use toolbox_state::network::{
    Connectivity, DefaultRoute, Radio, RadioAccess, RadioKind, RadioSwitch, RadioTarget,
};
use toolbox_state::parts::InstalledPackages;
use toolbox_state::services::{ActiveState, FileState};
use toolbox_state::settings::CurrentWifiBackend;
use toolbox_state::testing::services::unit;
use toolbox_system::{
    Cards, Checked, ConnectivityCheck, NetworkActions, NetworkSource, Probe, ProbeError, ProbeIssue,
};

use crate::common::{Fixture, SMALLEST, TALL, WIDTH, open_tab, packages, queued_shown, window};
use crate::look::look_for;
use crate::system::{first_read, settle, step_until};

const LAPTOP_LSPCI: &str = toolbox_system::testing::network::BARE_METAL_LSPCI_NN;

/// One Wi-Fi radio, a router, the PCI cards of a bare-metal laptop and no
/// lsusb.
struct Machine;

/// The internet is there, and every switch works.
struct Actions;

/// `NetworkManager` running, Bluetooth stopped, `GeoClue` on demand.
struct Units;

impl NetworkSource for Machine {
    fn default_route(&self) -> Result<DefaultRoute, ProbeError> {
        Ok(DefaultRoute {
            gateway: Some("192.168.1.1".parse().unwrap()),
            interface: Some(toolbox_text::plain("wlan0")),
        })
    }

    fn radios(&self) -> Result<Vec<Radio>, ProbeError> {
        Ok(vec![Radio {
            kind: Some(RadioKind::Wifi),
            soft: false,
            hard: false,
        }])
    }

    fn radio_access(&self) -> RadioAccess {
        RadioAccess::Allowed
    }

    fn pci_devices(&self) -> Result<Vec<Device>, ProbeError> {
        Ok(pci_devices(LAPTOP_LSPCI))
    }

    fn usb_devices(&self) -> Result<Vec<Device>, ProbeError> {
        Err(ProbeError::Unavailable)
    }
}

impl UnitLister for Units {
    fn list(&self, scope: UnitScope) -> Boxed<UnitList> {
        Box::pin(async move {
            let units = match scope {
                UnitScope::System => vec![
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
                    unit("geoclue.service", ActiveState::Inactive, FileState::Static),
                ],
                UnitScope::User => Vec::new(),
            };

            Ok(Arc::new(units))
        })
    }
}

impl NetworkActions for Actions {
    fn connectivity(&self, _check: ConnectivityCheck) -> Checked {
        Box::pin(async { Connectivity::Full })
    }

    fn interface_cards(&self) -> Cards {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn set_radio(&self, _target: RadioTarget, _switch: RadioSwitch) -> Result<(), ProbeError> {
        Ok(())
    }
}

fn module(name: &str) -> KernelModule {
    KernelModule::new(name).unwrap()
}

/// `iwlwifi` loaded, `r8169` offered, traceroute installed.
fn system() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(ModuleFacts {
        loaded: BTreeSet::from([module("iwlwifi")]),
        modules: vec![
            NetworkModule {
                name: module("iwlwifi"),
                category: Category::Wireless,
            },
            NetworkModule {
                name: module("r8169"),
                category: Category::Ethernet,
            },
        ],
        blacklists: vec![BlacklistEntry {
            module: module("pcspkr"),
            file: toolbox_text::plain("/usr/lib/modprobe.d/quiet.conf"),
            own: false,
        }],
    });
    snapshot.insert(InstalledPackages(packages(&["traceroute"])));
    snapshot.insert(CurrentWifiBackend(toolbox_plan::WifiBackend::WpaSupplicant));
    snapshot
}

pub fn network() -> Fixture {
    network_on(Theme::Dark)
}

pub fn network_on(theme: Theme) -> Fixture {
    network_with_on(system(), Vec::new(), theme)
}

/// The Network page with the system read as `probed` and the read's
/// `issues`.
pub fn network_with(probed: Snapshot, issues: Vec<ProbeIssue>) -> Fixture {
    network_with_on(probed, issues, Theme::Dark)
}

pub fn network_with_on(probed: Snapshot, issues: Vec<ProbeIssue>, theme: Theme) -> Fixture {
    let runtime = Runtime::new().unwrap();
    let handle = runtime.handle().clone();
    let look = look_for(&runtime, theme);
    let mut harness = window(TALL).with_theme(theme).build_eframe(move |cc| {
        let probe = move || (probed.clone(), issues.clone());
        let units = units::spawn(
            &handle,
            toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
            Arc::new(Units),
            Duration::ZERO,
        );

        App::new(
            cc,
            Setup {
                queue: Queue::in_memory(ChangeSet::default()),
                desktop: DesktopPorts {
                    look,
                    ..DesktopPorts::default()
                },
                system: SystemPorts {
                    snapshot: Some(snapshot::spawn(
                        &handle,
                        toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
                        probe,
                    )),
                    units: Some(units),
                    ..SystemPorts::default()
                },
                pages: PagePorts {
                    network: Some(NetworkSetup {
                        runtime: handle.clone(),
                        source: Arc::new(Machine),
                        actions: Arc::new(Actions),
                        address: Arc::new(DryRunAddress),
                    }),
                    ..PagePorts::default()
                },
                ..Setup::default()
            },
        )
    });

    first_read(&mut harness);
    harness.get_by_role_and_label(Role::Tab, "Network").click();
    step_until(&mut harness, "the page's reads", |harness| {
        harness.query_by_label("wlan0").is_some() && harness.query_by_label("Connected").is_some()
    });
    settle(&mut harness);

    Fixture::new(harness, runtime)
}

#[test]
fn the_public_address_shows_after_a_click() {
    let mut fixture = network();
    let harness = fixture.harness();

    assert!(harness.query_by_label("192.168.1.1").is_some());

    harness.get_by_label("Show Public Address").click();
    step_until(harness, "the address", |harness| {
        harness.query_by_label_contains("203.0.113.7").is_some()
    });
}

#[test]
fn a_blacklisted_driver_waits_in_the_queue() {
    let mut fixture = network();
    let harness = fixture.harness();
    open_tab(harness, "Drivers");

    harness.get_by_label("More actions for r8169").click();
    harness.run();
    harness.get_by_label("Queue Blacklist").click();
    harness.run();

    assert!(
        harness
            .query_by_label("Queued: add to the blacklist")
            .is_some()
    );
    assert!(queued_shown(harness));
}

#[test]
fn a_driver_without_a_note_sits_level_with_its_button() {
    let mut fixture = network();
    let harness = fixture.harness();
    open_tab(harness, "Drivers");

    // The row's name, not the row itself, which carries the same label.
    let name = harness
        .query_all_by_label("r8169")
        .map(|node| node.rect())
        .min_by(|left, right| left.width().total_cmp(&right.width()))
        .unwrap();

    let button = harness.get_by_label("Load, r8169").rect();

    assert!(
        (name.center().y - button.center().y).abs() < 1.5,
        "name at {name:?}, button at {button:?}"
    );
}

#[test]
fn a_long_device_name_wraps_above_its_kind_at_every_width() {
    let mut fixture = network();
    let harness = fixture.harness();
    open_tab(harness, "Hardware");

    for width in [SMALLEST.0, 800.0, WIDTH] {
        harness.set_size(egui::vec2(width, TALL));
        settle(harness);

        for (name, kind) in [("RTL8111/8168", "Ethernet"), ("MT7922", "Wireless")] {
            // The row's name, not the row itself, which carries the same label.
            // The name's box runs past its capitals, as a raised title line does, so
            // the kind must start below the middle of the name, not its box.
            let name = harness
                .query_all_by_label_contains(name)
                .map(|node| node.rect())
                .min_by(|left, right| left.width().total_cmp(&right.width()))
                .unwrap();

            let kind = harness.get_by_label(kind).rect();
            assert!(
                kind.top() >= name.center().y,
                "width {width}: name at {name:?}, kind at {kind:?}"
            );
        }
    }
}

#[test]
fn the_tools_say_when_the_packages_are_unread() {
    let issue = ProbeIssue {
        probe: Probe::Packages,
        error: ProbeError::fake("no pacman"),
    };

    let mut fixture = network_with(Snapshot::default(), vec![issue]);
    let harness = fixture.harness();

    open_tab(harness, "Tools");
    settle(harness);
    harness.snapshot("network/error_dark");
}

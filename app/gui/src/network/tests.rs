use core::net::IpAddr;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use core::time::Duration;
use std::sync::Arc;

use tokio::runtime::Runtime;
use toolbox_core::features::PlanEnd;
use toolbox_https::RequestError;
use toolbox_services::address::AddressSource;
use toolbox_state::Snapshot;
use toolbox_state::network::hardware::Device;
use toolbox_state::network::{
    Connectivity, DefaultRoute, Radio, RadioAccess, RadioKind, RadioSwitch, RadioTarget,
};
use toolbox_system::{
    CallError, Cards, Checked, ConnectivityCheck, NetworkActions, NetworkSource, ProbeError,
};

use super::jobs::Landed;
use super::{Address, Network, NetworkSetup};
use crate::page::PageId;
use crate::page_service::PageService as _;
use crate::read::Read;
use crate::testing::until;

#[derive(Default)]
struct Machine {
    offline: AtomicBool,
    switches: AtomicUsize,
    routes: AtomicUsize,
    manager: Manager,
}

/// How NetworkManager answers.
#[derive(Clone, Copy, Default)]
enum Manager {
    #[default]
    Up,
    Down,
    Hanging,
    Crashing,
}

struct Service(bool);

/// Dies before it has an answer.
struct Crashing;

struct Actions(Arc<Machine>);

impl NetworkSource for Machine {
    fn default_route(&self) -> Result<DefaultRoute, ProbeError> {
        self.routes.fetch_add(1, Ordering::SeqCst);
        if self.offline.load(Ordering::SeqCst) {
            return Ok(DefaultRoute {
                gateway: None,
                interface: None,
            });
        }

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

    /// Only Bluetooth switches.
    fn set_radio(&self, target: RadioTarget, _switch: RadioSwitch) -> Result<(), ProbeError> {
        self.switches.fetch_add(1, Ordering::SeqCst);
        match target {
            RadioTarget::Bluetooth => Ok(()),
            RadioTarget::Wifi | RadioTarget::All => Err(ProbeError::fake("denied")),
        }
    }

    fn pci_devices(&self) -> Result<Vec<Device>, ProbeError> {
        Err(ProbeError::Unavailable)
    }

    fn usb_devices(&self) -> Result<Vec<Device>, ProbeError> {
        Ok(Vec::new())
    }
}

impl AddressSource for Service {
    fn answer(&self) -> Result<String, RequestError> {
        if self.0 {
            Ok("<Response><Ip>203.0.113.7</Ip></Response>".to_owned())
        } else {
            Err(RequestError::NoAnswer(Arc::new(
                toolbox_https::ClientError::Io(std::io::Error::other("offline")),
            )))
        }
    }
}

impl AddressSource for Crashing {
    fn answer(&self) -> Result<String, RequestError> {
        panic!("the lookup stops here")
    }
}

impl NetworkActions for Actions {
    fn connectivity(&self, _check: ConnectivityCheck) -> Checked {
        let state = if self.0.offline.load(Ordering::SeqCst) {
            Connectivity::None
        } else {
            Connectivity::Full
        };

        Box::pin(async move { state })
    }

    fn interface_cards(&self) -> Cards {
        let manager = self.0.manager;
        Box::pin(async move {
            match manager {
                Manager::Up => Ok(Vec::new()),
                Manager::Down => Err(CallError::Unavailable),
                Manager::Hanging => Err(CallError::TimedOut {
                    after: Duration::from_secs(5),
                }),
                Manager::Crashing => panic!("the read stops here"),
            }
        })
    }

    fn set_radio(&self, target: RadioTarget, switch: RadioSwitch) -> Result<(), ProbeError> {
        self.0.set_radio(target, switch)
    }
}

fn network(runtime: &Runtime, machine: &Arc<Machine>, address: Arc<dyn AddressSource>) -> Network {
    Network::new(
        Some(NetworkSetup {
            runtime: runtime.handle().clone(),
            source: Arc::<Machine>::clone(machine),
            actions: Arc::new(Actions(Arc::clone(machine))),
            address,
        }),
        egui::Context::default(),
    )
}

fn start(online: bool) -> (Runtime, Arc<Machine>, Network) {
    let runtime = Runtime::new().unwrap();
    let machine = Arc::new(Machine::default());
    let network = network(&runtime, &machine, Arc::new(Service(online)));
    (runtime, machine, network)
}

fn settle(network: &mut Network, done: impl Fn(&Network) -> bool) {
    until("the read never ended", || {
        network.take(PageId::Home, &Snapshot::default());
        done(network)
    });
}

#[test]
fn nothing_is_read_before_the_page_opens() {
    let (_runtime, machine, mut network) = start(true);

    network.plan_finished(PlanEnd::Succeeded);

    // A wrong read would run on a runtime thread, so it gets the time to
    // land before the count.
    std::thread::sleep(Duration::from_millis(50));
    network.take(PageId::Home, &Snapshot::default());

    assert_eq!(machine.routes.load(Ordering::SeqCst), 0);
    assert_eq!(network.status(), None);
    assert_eq!(network.connectivity(), None);
}

#[test]
fn opening_reads_the_status_the_internet_and_the_hardware() {
    let (_runtime, _machine, mut network) = start(true);

    network.open();
    settle(&mut network, |shown| {
        shown.status().is_some() && shown.connectivity().is_some() && shown.hardware().is_some()
    });

    let status = network.status().unwrap();
    assert_eq!(
        status
            .route
            .known()
            .and_then(|route| route.interface.as_deref()),
        Some("wlan0")
    );
    assert_eq!(network.connectivity(), Some(Connectivity::Full));
    let hardware = network.hardware().unwrap();
    assert_eq!(
        (&hardware.pci, &hardware.usb),
        (&Read::Unavailable, &Read::Known(Vec::new()))
    );
}

/// NetworkManager tells of the change, and the Connection card shows what
/// the interface cards under it show.
#[test]
fn a_change_of_the_network_reads_the_route_and_the_internet_again() {
    let (_runtime, machine, mut network) = start(true);
    network.open();
    settle(&mut network, |shown| {
        shown.status().is_some() && shown.connectivity().is_some()
    });

    machine.offline.store(true, Ordering::SeqCst);
    let jobs = network.jobs.as_ref().unwrap();
    jobs.answers.send(Landed::Changed(Read::Known(Vec::new())));

    settle(&mut network, |shown| {
        let route = shown.status().and_then(|status| status.route.known());
        shown.connectivity() == Some(Connectivity::None)
            && route.is_some_and(|route| route.gateway.is_none())
    });
}

#[test]
fn the_address_is_asked_only_on_request_and_can_be_forgotten() {
    let (_runtime, _machine, mut network) = start(true);

    assert_eq!(*network.address(), Address::NotAsked);

    network.lookup_address();
    assert_eq!(*network.address(), Address::Loading);
    settle(&mut network, |shown| *shown.address() != Address::Loading);

    let known: IpAddr = "203.0.113.7".parse().unwrap();
    assert_eq!(*network.address(), Address::Known(known));

    network.forget_address();
    assert_eq!(*network.address(), Address::NotAsked);
}

#[test]
fn an_unreachable_service_leaves_the_address_unknown() {
    let (_runtime, _machine, mut network) = start(false);

    network.lookup_address();
    settle(&mut network, |shown| *shown.address() != Address::Loading);

    assert_eq!(*network.address(), Address::Failed);
}

#[test]
fn a_lookup_that_panicked_leaves_the_address_unknown() {
    let runtime = Runtime::new().unwrap();
    let mut network = network(&runtime, &Arc::default(), Arc::new(Crashing));

    network.lookup_address();
    settle(&mut network, |shown| *shown.address() != Address::Loading);

    assert_eq!(*network.address(), Address::Failed);
}

/// Without NetworkManager there are no interfaces to show. One that hangs
/// or a read that died is a failure the page names.
#[test]
fn a_missing_networkmanager_is_told_apart_from_one_that_failed() {
    for (manager, read) in [
        (Manager::Up, Read::Known(Vec::new())),
        (Manager::Down, Read::Unavailable),
        (Manager::Hanging, Read::Failed),
        (Manager::Crashing, Read::Failed),
    ] {
        let runtime = Runtime::new().unwrap();
        let machine = Arc::new(Machine {
            manager,
            ..Machine::default()
        });

        let mut network = network(&runtime, &machine, Arc::new(Service(true)));

        network.open();
        settle(&mut network, |shown| *shown.interfaces() != Read::NotAsked);

        assert_eq!(*network.interfaces(), read);
    }
}

#[test]
fn a_refused_radio_switch_is_remembered() {
    let (_runtime, machine, mut network) = start(true);

    network.set_radio(RadioTarget::Wifi, RadioSwitch::Block);
    settle(&mut network, Network::radio_failed);

    assert_eq!(machine.switches.load(Ordering::SeqCst), 1);
}

/// Both answers are in before the frame takes them.
#[test]
fn a_switch_of_another_radio_keeps_the_failure_of_the_first() {
    let (_runtime, machine, mut network) = start(true);

    network.set_radio(RadioTarget::Wifi, RadioSwitch::Block);
    network.set_radio(RadioTarget::Bluetooth, RadioSwitch::Block);
    until("a radio was never switched", || {
        machine.switches.load(Ordering::SeqCst) == 2
    });

    // The answers get the time to land before the look.
    std::thread::sleep(Duration::from_millis(50));
    network.take(PageId::Home, &Snapshot::default());

    assert!(network.radio_failed());
}

#[test]
fn a_new_switch_forgets_the_one_that_failed() {
    let (_runtime, _machine, mut network) = start(true);
    network.set_radio(RadioTarget::Wifi, RadioSwitch::Block);
    settle(&mut network, Network::radio_failed);

    network.set_radio(RadioTarget::Bluetooth, RadioSwitch::Block);

    assert!(!network.radio_failed());
}

#[test]
fn a_refresh_forgets_a_refused_radio_switch() {
    let (_runtime, _machine, mut network) = start(true);
    network.set_radio(RadioTarget::Wifi, RadioSwitch::Block);
    settle(&mut network, Network::radio_failed);

    network.refresh();

    assert!(!network.radio_failed());
}

#[test]
fn an_answer_that_lands_after_a_forget_is_dropped() {
    let (_runtime, _machine, mut network) = start(true);

    network.lookup_address();
    network.forget_address();
    assert_eq!(*network.address(), Address::Forgotten);

    // The answer gets the time to land before the look.
    std::thread::sleep(Duration::from_millis(50));
    network.take(PageId::Home, &Snapshot::default());

    assert_eq!(*network.address(), Address::NotAsked);
}

#[test]
fn a_new_ask_after_a_forget_shows_its_own_answer() {
    let (_runtime, _machine, mut network) = start(true);

    network.lookup_address();
    network.forget_address();
    network.lookup_address();
    settle(&mut network, |shown| *shown.address() != Address::Loading);

    let known: IpAddr = "203.0.113.7".parse().unwrap();
    assert_eq!(*network.address(), Address::Known(known));
}

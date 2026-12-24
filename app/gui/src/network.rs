//! What the Network page keeps between frames: the route, the radios, the
//! internet as NetworkManager sees it, the device lists and the public
//! address once asked.
//!
//! Everything is read by the page itself, once it opened, again on
//! Refresh and after every plan. The reads block or wait for D-Bus, so
//! they run on the runtime and wake the frame with their result.

mod edits;
mod jobs;
mod live;
#[cfg(any(test, feature = "selftest"))]
pub mod samples;
#[cfg(test)]
mod tests;

use core::net::IpAddr;

use jobs::Jobs;
pub use jobs::{DryRunActions, DryRunAddress, NetworkSetup};
use toolbox_services::address::AddressProblem;
use toolbox_state::network::hardware::Device;
use toolbox_state::network::{
    Connectivity, DefaultRoute, InterfaceCard, Radio, RadioAccess, RadioSwitch, RadioTarget,
};
use toolbox_system::ConnectivityCheck;

use crate::read::Read;
use crate::refused::{Refused, Slot};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusRead {
    pub route: Read<DefaultRoute>,
    pub radios: Read<Vec<Radio>>,
    pub access: RadioAccess,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hardware {
    pub pci: Read<Vec<Device>>,
    pub usb: Read<Vec<Device>>,
}

/// The public address, asked only after a click.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Address {
    #[default]
    NotAsked,
    Loading,
    /// Hidden while its lookup ran, so its answer is dropped when it
    /// lands. The lane already drops the answers of older lookups.
    Forgotten,
    Known(IpAddr),
    Failed,
}

#[derive(Debug, Default)]
pub struct Network {
    opened: bool,
    status: Option<StatusRead>,
    connectivity: Option<Connectivity>,
    hardware: Option<Hardware>,
    interfaces: Read<Vec<InterfaceCard>>,
    address: Address,
    /// A radio switch failed. The next click on a switch or a Refresh
    /// clears it.
    radio_failed: bool,
    /// The radios and routes are read and their answer is not in yet.
    status_reading: bool,
    refusal: Slot<NetworkRefusal>,
    /// `None` in tests that need no reads.
    jobs: Option<Jobs>,
}

pub type NetworkRefusal = Refused<toolbox_core::features::network::Refusal>;

impl Network {
    pub fn new(setup: Option<NetworkSetup>, ctx: egui::Context) -> Self {
        Self {
            jobs: setup.map(|setup| Jobs::new(setup, ctx)),
            ..Self::default()
        }
    }

    pub const fn status(&self) -> Option<&StatusRead> {
        self.status.as_ref()
    }

    /// Whether the radios and routes are read.
    pub const fn reading(&self) -> bool {
        self.status_reading
    }

    pub const fn connectivity(&self) -> Option<Connectivity> {
        self.connectivity
    }

    pub const fn hardware(&self) -> Option<&Hardware> {
        self.hardware.as_ref()
    }

    pub const fn interfaces(&self) -> &Read<Vec<InterfaceCard>> {
        &self.interfaces
    }

    pub const fn address(&self) -> &Address {
        &self.address
    }

    pub const fn radio_failed(&self) -> bool {
        self.radio_failed
    }

    /// The page shows: its first look reads everything and asks
    /// NetworkManager to check the internet now.
    pub fn open(&mut self) {
        if !self.opened {
            self.opened = true;
            self.read_all(ConnectivityCheck::Again);
            if let Some(jobs) = &self.jobs {
                jobs.watch_interfaces();
            }
        }
    }

    /// A refused switch is old news once the user reads the radios again.
    pub fn refresh(&mut self) {
        self.radio_failed = false;
        self.read_all(ConnectivityCheck::Again);
    }

    pub fn set_radio(&mut self, target: RadioTarget, switch: RadioSwitch) {
        self.radio_failed = false;
        if let Some(jobs) = &self.jobs {
            jobs.set_radio(target, switch);
        }
    }

    pub fn lookup_address(&mut self) {
        let Some(jobs) = &self.jobs else {
            return;
        };

        if self.address != Address::Loading {
            self.address = Address::Loading;
            jobs.lookup_address();
        }
    }

    /// Forgets the address, so it shows only while the user wants it.
    pub fn forget_address(&mut self) {
        self.address = if self.address == Address::Loading {
            Address::Forgotten
        } else {
            Address::NotAsked
        };
    }

    fn read_all(&mut self, check: ConnectivityCheck) {
        if let Some(jobs) = &self.jobs {
            self.status_reading = true;
            jobs.read_status();
            jobs.check_connectivity(check);
            jobs.read_hardware();
            jobs.read_interfaces();
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl Network {
    /// The cards a page test shows, with the rest of the state.
    #[must_use = "the cards are kept in the state it returns"]
    pub fn with_interfaces(mut self, cards: Vec<InterfaceCard>) -> Self {
        self.interfaces = Read::Known(cards);
        self
    }

    /// The state after NetworkManager failed to name the interfaces.
    #[must_use = "the failure is kept in the state it returns"]
    pub fn with_failed_interfaces(mut self) -> Self {
        self.interfaces = Read::Failed;
        self
    }

    /// The state after a radio switch that failed.
    #[must_use = "the failure is kept in the state it returns"]
    pub const fn with_failed_switch(mut self) -> Self {
        self.radio_failed = true;
        self
    }

    /// The state a page test shows, without reads.
    pub fn showing(
        status: Option<StatusRead>,
        connectivity: Option<Connectivity>,
        hardware: Option<Hardware>,
        address: Address,
    ) -> Self {
        Self {
            opened: true,
            status,
            connectivity,
            hardware,
            address,
            ..Self::default()
        }
    }
}

/// Only the address is kept: of a failure nothing but that it failed, as
/// its reason may hold parts of the answer.
fn settled(answer: Result<IpAddr, AddressProblem>) -> Address {
    match answer {
        Ok(address) => Address::Known(address),
        Err(problem) => {
            let kind = match problem {
                AddressProblem::NoAnswer(_) => "no answer",
                AddressProblem::NotUnderstood => "answer not understood",
            };

            tracing::info!("no public address: {kind}");
            Address::Failed
        }
    }
}

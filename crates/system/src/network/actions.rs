//! What the Network page does to the machine outside a plan: switch a
//! radio and make NetworkManager check the way to the internet. A dry run
//! (the self-test) does none of it.

#[cfg(test)]
mod tests;

use core::pin::Pin;
use std::fmt;
use std::sync::Arc;

use toolbox_state::network::{Connectivity, InterfaceCard, RadioSwitch, RadioTarget};

use super::interfaces::system_cards;
use super::online::{ConnectivityCheck, connectivity};
use crate::{CallError, NetworkSource, ProbeError};

pub type Checked = Pin<Box<dyn Future<Output = Connectivity> + Send>>;

pub type Cards = Pin<Box<dyn Future<Output = Result<Vec<InterfaceCard>, CallError>> + Send>>;

pub trait NetworkActions: Send + Sync {
    /// The way to the internet, checked again or as last checked.
    fn connectivity(&self, check: ConnectivityCheck) -> Checked;

    /// The interface cards, read from NetworkManager over D-Bus.
    fn interface_cards(&self) -> Cards;

    /// Blocks or unblocks a radio. Blocks, so call it off the GUI thread.
    ///
    /// # Errors
    ///
    /// When rfkill cannot run or fails.
    fn set_radio(&self, target: RadioTarget, switch: RadioSwitch) -> Result<(), ProbeError>;
}

pub struct SystemActions {
    network: Arc<dyn NetworkSource>,
}

impl fmt::Debug for SystemActions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SystemActions").finish_non_exhaustive()
    }
}

impl SystemActions {
    pub fn new(network: Arc<dyn NetworkSource>) -> Self {
        Self { network }
    }
}

impl NetworkActions for SystemActions {
    fn connectivity(&self, check: ConnectivityCheck) -> Checked {
        Box::pin(connectivity(check))
    }

    fn interface_cards(&self) -> Cards {
        Box::pin(system_cards())
    }

    fn set_radio(&self, target: RadioTarget, switch: RadioSwitch) -> Result<(), ProbeError> {
        self.network.set_radio(target, switch)
    }
}

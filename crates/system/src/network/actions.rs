//! What the Network page does to the machine outside a plan: switch a
//! radio and make NetworkManager check the way to the internet. A dry run
//! (the self-test) does none of it.

#[cfg(test)]
mod tests;

use core::pin::Pin;
use std::ffi::OsString;

use toolbox_plan::protocol::RealRun;
use toolbox_state::network::{
    Connectivity, InterfaceCard, RadioSwitch, RadioTarget, rfkill_arguments,
};

use super::interfaces::system_cards;
use super::online::{ConnectivityCheck, connectivity};
use crate::{CallError, ProbeError, command};

const RFKILL: &str = "/usr/bin/rfkill";

pub type Checked = Pin<Box<dyn Future<Output = Connectivity> + Send>>;

pub type Cards = Pin<Box<dyn Future<Output = Result<Vec<InterfaceCard>, CallError>> + Send>>;

pub trait NetworkActions: Send + Sync {
    /// The way to the internet, checked again or as last checked.
    fn connectivity(&self, check: ConnectivityCheck) -> Checked;

    /// The interface cards, read from NetworkManager over D-Bus.
    fn interface_cards(&self) -> Cards;

    /// Blocks or unblocks radios with `rfkill`, as the user. Blocks, so call
    /// it off the GUI thread.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without `rfkill`, a failed [`ProbeError`]
    /// with its first complaint when it refuses.
    fn set_radio(&self, target: RadioTarget, switch: RadioSwitch) -> Result<(), ProbeError>;
}

#[derive(Debug)]
pub struct SystemActions {
    rfkill: OsString,
}

impl SystemActions {
    pub fn system(real: RealRun) -> Self {
        Self::new(RFKILL, real)
    }

    fn new(rfkill: impl Into<OsString>, _real: RealRun) -> Self {
        Self {
            rfkill: rfkill.into(),
        }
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
        command::output(&self.rfkill, &rfkill_arguments(target, switch)).map(drop)
    }
}

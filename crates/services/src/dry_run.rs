//! What stands in for the adapters that act at once or leave the machine
//! in a dry run of the window and of the command line.
//! [`crate::diagnostics::DryRunTransport`] is the one of the report upload.

#[cfg(any(test, feature = "testing", feature = "selftest"))]
pub mod samples;
#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use std::sync::Arc;

use toolbox_https::RequestError;
use toolbox_plan::{Mirrorlist, SAMPLE_MIRRORS};
use toolbox_state::network::{RadioSwitch, RadioTarget};
use toolbox_system::mirrors::{MirrorRanking, RankError};
use toolbox_system::{Cards, Checked, ConnectivityCheck, NetworkActions, ProbeError, connectivity};

use crate::address::AddressSource;

/// An address no machine has (TEST-NET-3 of RFC 5737), so a self-test
/// screenshot never shows a real one.
const STAND_IN_ANSWER: &str = "<Response><Ip>203.0.113.7</Ip><Status>OK</Status></Response>";

/// Stands in for the address service: no request leaves the machine.
#[derive(Clone, Copy, Debug)]
pub struct DryRunAddress;

/// Reads the last internet check and switches no radio.
#[derive(Clone, Copy, Debug)]
pub struct DryRunActions;

/// Answers the placeholder list at once: `rate-mirrors` would run for
/// minutes and ask every mirror.
#[derive(Clone, Copy, Debug)]
pub struct SampleMirrors;

impl AddressSource for DryRunAddress {
    fn answer(&self) -> Result<String, RequestError> {
        Ok(STAND_IN_ANSWER.to_owned())
    }
}

impl NetworkActions for DryRunActions {
    fn connectivity(&self, _check: ConnectivityCheck) -> Checked {
        Box::pin(connectivity(ConnectivityCheck::Last))
    }

    #[cfg(feature = "selftest")]
    fn interface_cards(&self) -> Cards {
        Box::pin(core::future::ready(Ok(samples::cards())))
    }

    #[cfg(not(feature = "selftest"))]
    fn interface_cards(&self) -> Cards {
        Box::pin(toolbox_system::system_cards())
    }

    fn set_radio(&self, target: RadioTarget, switch: RadioSwitch) -> Result<(), ProbeError> {
        tracing::info!("dry run: {target:?} would get {switch:?}");
        Ok(())
    }
}

impl MirrorRanking for SampleMirrors {
    fn rank(&self, _cancel: &Arc<AtomicBool>) -> Result<Mirrorlist, RankError> {
        Mirrorlist::new(SAMPLE_MIRRORS).map_err(RankError::Invalid)
    }
}

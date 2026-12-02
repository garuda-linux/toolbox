//! NetworkManager's system-wide DNS provider and Wi-Fi backend. Each is
//! one setting, so the item is [`Single`].

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::sync::LazyLock;

use toolbox_plan::{
    DnsProvider, KnownPackage, PackageName, PlannedAction, RootAction, WifiBackend,
};
pub use toolbox_state::settings::{CurrentDns, CurrentWifiBackend};

use super::{each, install};
use crate::SummaryCode;
use crate::domain::{Domain, Single, Stage, Staged, Summary};

static IWD: LazyLock<PackageName> = LazyLock::new(|| const { KnownPackage::new("iwd") }.name());

#[derive(Debug)]
pub struct Dns;

/// Runs after the services, as the last system step: it restarts
/// NetworkManager, and steps before it may still need the network.
#[derive(Debug)]
pub struct WifiBackends;

impl crate::domain::Sealed for Dns {}

impl Domain for Dns {
    type Item = Single;
    type State = CurrentDns;
    type Wish = DnsProvider;

    const ID: &'static str = "dns";
    const STAGE: Stage = Stage::FILES;
    const CODES: &'static [SummaryCode] = &[SummaryCode::Dns];

    fn is_satisfied(_item: &Single, wish: &DnsProvider, state: &CurrentDns) -> bool {
        state.0 == *wish
    }

    fn plan(changes: &[(&Single, &DnsProvider)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |_, provider| RootAction::SetDns {
            provider: *provider,
        })
    }

    fn key(_item: &Single) -> Cow<'_, str> {
        super::single_key::<Self>()
    }

    fn summary(_item: &Single, wish: &DnsProvider) -> Summary {
        Summary::of(SummaryCode::Dns, wish.into_str())
    }
}

impl crate::domain::Sealed for WifiBackends {}

impl Domain for WifiBackends {
    type Item = Single;
    type State = CurrentWifiBackend;
    type Wish = WifiBackend;

    const ID: &'static str = "wifi-backend";
    const STAGE: Stage = Stage::SERVICES.after(20);
    const CODES: &'static [SummaryCode] = &[SummaryCode::WifiBackend];

    fn is_satisfied(_item: &Single, wish: &WifiBackend, state: &CurrentWifiBackend) -> bool {
        state.0 == *wish
    }

    /// `plan` cannot see the snapshot, so iwd is always installed first:
    /// pacman's `--needed` makes that a no-op when it is there already.
    fn plan(changes: &[(&Single, &WifiBackend)]) -> Vec<Staged> {
        changes
            .iter()
            .flat_map(|(_, backend)| {
                let install = match backend {
                    WifiBackend::Iwd => Some(install(&IWD)),
                    WifiBackend::WpaSupplicant => None,
                };

                install
                    .into_iter()
                    .chain([RootAction::SetWifiBackend { backend: **backend }])
            })
            .map(PlannedAction::Root)
            .map(|action| Staged::at(Self::STAGE, action))
            .collect()
    }

    fn key(_item: &Single) -> Cow<'_, str> {
        super::single_key::<Self>()
    }

    fn summary(_item: &Single, wish: &WifiBackend) -> Summary {
        Summary::of(SummaryCode::WifiBackend, wish.into_str())
    }
}

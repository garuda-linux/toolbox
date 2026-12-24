use core::net::IpAddr;
use std::collections::BTreeSet;

use toolbox_plan::{DnsProvider, GarudaUpdateFlag, Toggle, WifiBackend};

/// What the toolbox's NetworkManager drop-in names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurrentDns {
    /// The provider of its server, the default without a drop-in.
    Provider(DnsProvider),
    /// A server of no known provider, which no choice of the app writes.
    Custom(IpAddr),
}

impl CurrentDns {
    pub const fn provider(&self) -> Option<&DnsProvider> {
        match self {
            Self::Provider(provider) => Some(provider),
            Self::Custom(_) => None,
        }
    }

    pub const fn custom(&self) -> Option<IpAddr> {
        match self {
            Self::Provider(_) => None,
            Self::Custom(address) => Some(*address),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurrentWifiBackend(pub WifiBackend);

/// Whether `/etc/hosts` blocks any domain, as hblock's header counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HblockState(pub Toggle);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GarudaUpdateConfig(pub BTreeSet<GarudaUpdateFlag>);

impl crate::Part for CurrentDns {}

impl crate::Part for CurrentWifiBackend {}

impl crate::Part for GarudaUpdateConfig {}

impl crate::Part for HblockState {}

impl crate::SetPart for GarudaUpdateConfig {
    type Of = GarudaUpdateFlag;

    fn set(&self) -> &BTreeSet<GarudaUpdateFlag> {
        &self.0
    }
}

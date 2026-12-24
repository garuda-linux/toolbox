//! The settings the tests of the tweaks start from.

use std::collections::BTreeSet;

use toolbox_plan::{DnsProvider, GarudaUpdateFlag, Toggle, WifiBackend};
use toolbox_state::settings::{CurrentDns, CurrentWifiBackend, GarudaUpdateConfig, HblockState};

use crate::Snapshot;

/// Google's servers, `wpa_supplicant`, hblock off and garuda-update's AUR
/// updates on.
pub fn system() -> Snapshot {
    let mut snapshot = Snapshot::default();

    snapshot.insert(CurrentDns::Provider(DnsProvider::Google));
    snapshot.insert(CurrentWifiBackend(WifiBackend::WpaSupplicant));
    snapshot.insert(HblockState(Toggle::Off));
    snapshot.insert(GarudaUpdateConfig(BTreeSet::from([
        GarudaUpdateFlag::UpdateAur,
    ])));
    snapshot
}

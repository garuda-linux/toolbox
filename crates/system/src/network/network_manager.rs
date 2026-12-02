//! The two ways to ask NetworkManager whether the internet is reachable.
//! Not a ping to a public address, which tells nothing behind a firewall
//! that drops pings and sends a packet out on every refresh.

use toolbox_state::network::Connectivity;
use zbus::OwnedVariant;

pub(super) const NETWORK_MANAGER: &str = "org.freedesktop.NetworkManager";
pub(super) const NETWORK_MANAGER_PATH: &str = "/org/freedesktop/NetworkManager";

/// The property that holds the state of the last check, for a session
/// that may not ask for a new one.
pub(super) const CONNECTIVITY_PROPERTY: &str = "Connectivity";

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager",
    default_service = "org.freedesktop.NetworkManager",
    default_path = "/org/freedesktop/NetworkManager"
)]
pub(super) trait NetworkManager {
    /// Checks again now and answers the state.
    fn check_connectivity(&self) -> zbus::Result<u32>;
}

/// The state in the variant a property read answers. Anything but an
/// unsigned number counts as unknown.
pub(super) fn connectivity_from_value(value: &OwnedVariant) -> Connectivity {
    u32::try_from(value).map_or(Connectivity::Unknown, Connectivity::from_code)
}

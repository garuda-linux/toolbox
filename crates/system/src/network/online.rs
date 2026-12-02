//! What the Network page asks outside the snapshot: NetworkManager's
//! connectivity over D-Bus. The public address is `toolbox-services`'s.

use std::time::Duration;

use toolbox_plan::UnitScope;
use toolbox_state::network::Connectivity;
use zbus::fdo::PropertiesProxy;
use zbus::names::InterfaceName;

use super::network_manager::{
    CONNECTIVITY_PROPERTY, NETWORK_MANAGER, NETWORK_MANAGER_PATH, NetworkManagerProxy,
    connectivity_from_value,
};
use crate::bus::{CALL_TIMEOUT, CallError, bounded, connect};

/// NetworkManager's own check waits for its test page. The page shows
/// "unknown" rather than wait longer.
const CHECK_TIMEOUT: Duration = Duration::from_secs(15);

/// How fresh the answer about the way to the internet is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectivityCheck {
    /// NetworkManager checks now, which makes it fetch its test page.
    Again,
    /// The state of NetworkManager's last check.
    Last,
}

/// What NetworkManager says about the way to the internet, unknown
/// without it.
pub async fn connectivity(check: ConnectivityCheck) -> Connectivity {
    let connection = match connect(UnitScope::System).await {
        Ok(connection) => connection,
        Err(error) => {
            tracing::debug!("no connectivity state: {error}");
            return Connectivity::Unknown;
        }
    };

    if check == ConnectivityCheck::Again {
        let checked = bounded(CHECK_TIMEOUT, async {
            NetworkManagerProxy::new(&connection)
                .await?
                .check_connectivity()
                .await
        });

        match checked.await {
            Ok(code) => return Connectivity::from_code(code),
            Err(CallError::Unavailable) => return Connectivity::Unknown,
            // A session that may not ask for a check, or a check that took
            // too long, still leaves the state of the last one to read.
            Err(error) => tracing::debug!("NetworkManager did not check: {error}"),
        }
    }

    let last = bounded(CALL_TIMEOUT, async {
        PropertiesProxy::builder(&connection)
            .destination(NETWORK_MANAGER)
            .path(NETWORK_MANAGER_PATH)
            .build()
            .await?
            .get(
                InterfaceName::from_static_str_unchecked(NETWORK_MANAGER),
                CONNECTIVITY_PROPERTY,
            )
            .await
            .map_err(zbus::Error::from)
    });

    match last.await {
        Ok(value) => connectivity_from_value(&value),
        Err(error) => {
            tracing::debug!("no connectivity state: {error}");
            Connectivity::Unknown
        }
    }
}

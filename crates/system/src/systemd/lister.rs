//! Listing the units of a scope from systemd1 over D-Bus: system units
//! from the system bus, the user's own from the session bus.

use std::sync::Arc;

use futures_lite::future::Boxed;
use toolbox_plan::UnitScope;
use toolbox_state::services::UnitInfo;
use zbus::fdo::PeerProxy;

use super::{MANAGER_PATH, ManagerProxy, SYSTEMD_DESTINATION, unit_infos};
use crate::bus::{CALL_TIMEOUT, CallError, bounded, classify, connect, forget_shared, shared};

pub type UnitList = Result<Arc<Vec<UnitInfo>>, CallError>;

#[derive(Clone, Copy, Debug)]
pub struct Systemd;

/// Lists the units of a scope. Tests answer from memory.
pub trait UnitLister: Send + Sync {
    fn list(&self, scope: UnitScope) -> Boxed<UnitList>;
}

impl UnitLister for Systemd {
    fn list(&self, scope: UnitScope) -> Boxed<UnitList> {
        Box::pin(async move {
            let listed = list(scope).await;
            if listed.is_err() {
                forget_shared(scope);
            }

            listed
        })
    }
}

/// Whether systemd's manager answers on the bus of `scope`, on a
/// connection of its own. A ping reaches the manager without asking it
/// anything.
///
/// # Errors
///
/// The failure to reach the bus or the manager, classified.
pub async fn ping(scope: UnitScope) -> Result<(), CallError> {
    let connection = connect(scope).await?;

    bounded(CALL_TIMEOUT, async {
        PeerProxy::builder(&connection)
            .destination(SYSTEMD_DESTINATION)
            .path(MANAGER_PATH)
            .build()
            .await?
            .ping()
            .await
    })
    .await
}

/// Over the connection the watcher of the scope shares. A failure drops
/// it, as the bus may have gone. The two lists do not depend on each
/// other, so they are asked at once.
async fn list(scope: UnitScope) -> UnitList {
    let connection = shared(scope).await?;
    let manager = ManagerProxy::new(&connection)
        .await
        .map_err(|error| classify(&error))?;

    let (units, files) = tokio::try_join!(
        bounded(CALL_TIMEOUT, manager.list_units()),
        bounded(CALL_TIMEOUT, manager.list_unit_files()),
    )?;

    Ok(Arc::new(unit_infos(units, files)))
}

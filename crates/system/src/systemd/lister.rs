//! Listing the units of a scope from systemd1 over D-Bus: system units
//! from the system bus, the user's own from the session bus.

use std::collections::BTreeMap;
use std::fs::File;
use std::sync::Arc;

use futures_lite::future::Boxed;
use futures_util::future::join_all;
use toolbox_plan::{UnitName, UnitScope};
use toolbox_state::services::{Reload, UnitInfo, unit_file_description};
use toolbox_text::OutsideText;
use zbus::OwnedObjectPath;
use zbus::fdo::PeerProxy;
use zbus::proxy::CacheProperties;

use super::{
    MANAGER_PATH, ManagerProxy, SYSTEMD_DESTINATION, reload_asked, unit_infos, with_reloads,
};
use crate::bus::{CALL_TIMEOUT, CallError, bounded, connect, forget_shared, shared};

/// Unit files are small, a larger one is no unit file worth reading.
const MAX_UNIT_FILE_BYTES: usize = 64 * 1024;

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
    let connection = connect(scope.into()).await?;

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
        .map_err(CallError::from)?;

    let (units, files) = tokio::try_join!(
        bounded(CALL_TIMEOUT, manager.list_units()),
        bounded(CALL_TIMEOUT, manager.list_unit_files()),
    )?;

    let reloads = reloads(&connection, reload_asked(&units)).await;
    let mut infos = tokio::task::spawn_blocking(|| unit_infos(units, files, read_description))
        .await
        .unwrap_or_else(|failed| std::panic::resume_unwind(failed.into_panic()));

    with_reloads(&mut infos, &reloads);
    Ok(Arc::new(infos))
}

#[zbus::proxy(
    interface = "org.freedesktop.systemd1.Unit",
    default_service = "org.freedesktop.systemd1"
)]
trait Unit {
    #[zbus(property)]
    fn can_reload(&self) -> zbus::Result<bool>;
}

/// systemd's `CanReload` of each unit, asked at once. A unit whose answer
/// does not come stays unknown, so its reload is not refused.
async fn reloads(
    connection: &zbus::Connection,
    asked: Vec<(UnitName, OwnedObjectPath)>,
) -> BTreeMap<UnitName, Reload> {
    let answers = join_all(asked.into_iter().map(|(name, path)| async move {
        let can_reload = async {
            UnitProxy::builder(connection)
                .path(path)
                .cache_properties(CacheProperties::No)
                .build()
                .await?
                .can_reload()
                .await
        };

        (name, can_reload.await)
    }));

    let Ok(answers) = tokio::time::timeout(CALL_TIMEOUT, answers).await else {
        tracing::debug!("systemd did not say which units reload");
        return BTreeMap::new();
    };

    answers
        .into_iter()
        .filter_map(|(name, answer)| {
            answer
                .map_err(|error| tracing::debug!("{name} was not asked about reload: {error}"))
                .ok()
                .map(|can_reload| (name, Reload::from(can_reload)))
        })
        .collect()
}

/// The description in the unit file at `path`, as the user reads it.
fn read_description(path: &str) -> Option<OutsideText> {
    let file = File::open(path)
        .map_err(|error| tracing::debug!("{path} was not read: {error}"))
        .ok()?;

    let bytes = toolbox_fs::read_capped::<Vec<u8>>(file, MAX_UNIT_FILE_BYTES)
        .map_err(|error| tracing::debug!("{path} was not read: {error}"))
        .ok()??;

    unit_file_description(&String::from_utf8_lossy(&bytes))
}

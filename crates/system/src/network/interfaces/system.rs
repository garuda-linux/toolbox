//! The reads on the system bus: `GetAll` of NetworkManager's objects and
//! the `PropertiesChanged` signals below its root.

use futures_lite::StreamExt as _;
use serde_json::Value;
use toolbox_plan::UnitScope;
use toolbox_state::network::InterfaceCard;
use zbus::fdo::PropertiesProxy;
use zbus::names::InterfaceName;
use zbus::{Connection, MatchRule, MessageStream};

use super::json::properties_json;
use super::{NETWORK_MANAGER, NETWORK_MANAGER_PATH, PropertyReads, cards};
use crate::bus::{CALL_TIMEOUT, CallError, bounded, forget_shared, shared, subscribe};

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// The system connection the units share, see [`shared`].
struct SystemProperties(Connection);

impl PropertyReads for SystemProperties {
    async fn all(&self, path: &str, interface: &str) -> Result<Value, CallError> {
        let properties = bounded(CALL_TIMEOUT, async {
            PropertiesProxy::builder(&self.0)
                .destination(NETWORK_MANAGER)
                .path(path)
                .build()
                .await?
                .get_all(InterfaceName::try_from(interface)?)
                .await
                .map_err(zbus::Error::from)
        })
        .await?;

        Ok(properties_json(&properties))
    }
}

/// The cards of the system's NetworkManager.
///
/// # Errors
///
/// [`CallError::Unavailable`] without a bus or NetworkManager on it.
pub async fn system_cards() -> Result<Vec<InterfaceCard>, CallError> {
    let connection = shared(UnitScope::System).await?;
    let read = cards(&SystemProperties(connection)).await;

    if read.as_ref().is_err_and(CallError::of_the_connection) {
        forget_shared(UnitScope::System);
    }

    read
}

/// Calls `on_change` for each `PropertiesChanged` signal of NetworkManager
/// and its objects, until the bus ends the stream.
///
/// It follows on the system connection the units share. The end drops the
/// connection, so the next follow connects again.
///
/// # Errors
///
/// The failure to reach the bus or to add the match rule, classified.
pub async fn follow_property_changes<F>(mut on_change: F) -> Result<(), CallError>
where
    F: FnMut() + Send,
{
    let followed = async {
        let connection = shared(UnitScope::System).await?;
        let mut signals = property_changes(&connection).await?;

        while signals.next().await.is_some() {
            on_change();
        }

        Ok(())
    }
    .await;

    if followed
        .as_ref()
        .err()
        .is_none_or(CallError::of_the_connection)
    {
        forget_shared(UnitScope::System);
    }

    followed
}

async fn property_changes(connection: &Connection) -> Result<MessageStream, CallError> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(NETWORK_MANAGER)
        .interface(PROPERTIES)
        .member("PropertiesChanged")
        .path_namespace(NETWORK_MANAGER_PATH)
        .build()
        .map_err(CallError::from)?;

    subscribe(connection, rule).await
}

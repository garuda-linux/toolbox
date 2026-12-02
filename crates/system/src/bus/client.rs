//! A bounded D-Bus call and the bus for a unit scope. Most calls open
//! their own connection: they are rare. The unit lists read on every
//! change and share one, see `shared`.

use std::time::Duration;

use toolbox_plan::UnitScope;
use zbus::Connection;

use super::{CallError, classify};

pub const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// polkit's dialog waits for the user, but a call nobody answers must
/// still end.
pub const INTERACTIVE_TIMEOUT: Duration = Duration::from_secs(300);

/// # Errors
///
/// The failure to reach the bus, classified.
pub async fn connect(scope: UnitScope) -> Result<Connection, CallError> {
    let connection = match scope {
        UnitScope::System => Connection::system().await,
        UnitScope::User => Connection::session().await,
    };

    connection.map_err(|error| classify(&error))
}

/// A proxy call, cut off after `timeout`. [`CALL_TIMEOUT`] fits most
/// calls. A service that waits for the user or for a test page of its own
/// takes longer on purpose.
///
/// # Errors
///
/// [`CallError::TimedOut`] after `timeout`, the bus's error classified
/// otherwise.
pub async fn bounded<T>(
    timeout: Duration,
    reply: impl Future<Output = Result<T, zbus::Error>>,
) -> Result<T, CallError> {
    tokio::time::timeout(timeout, reply)
        .await
        .map_err(|_elapsed| CallError::TimedOut { after: timeout })?
        .map_err(|error| classify(&error))
}

//! A bounded D-Bus call and the bus for a unit scope. Most calls open
//! their own connection: they are rare. The unit lists read on every
//! change and share one, see `shared`.

use core::time::Duration;

use toolbox_plan::UnitScope;
use zbus::{Connection, MatchRule, MessageStream};

use super::CallError;

pub const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// polkit's dialog waits for the user, but a call nobody answers must
/// still end.
pub const INTERACTIVE_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    System,
    Session,
}

/// The user's own service manager listens on the session bus.
impl From<UnitScope> for Bus {
    fn from(scope: UnitScope) -> Self {
        match scope {
            UnitScope::System => Self::System,
            UnitScope::User => Self::Session,
        }
    }
}

/// zbus bounds neither its handshake nor its `Hello` call, so a bus that
/// accepts and never answers would hold the caller forever.
///
/// # Errors
///
/// [`CallError::TimedOut`] after [`CALL_TIMEOUT`], the failure to reach
/// the bus classified otherwise.
pub async fn connect(bus: Bus) -> Result<Connection, CallError> {
    bounded(CALL_TIMEOUT, async {
        match bus {
            Bus::System => Connection::system().await,
            Bus::Session => Connection::session().await,
        }
    })
    .await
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
        .map_err(CallError::from)
}

/// The signals that fit `rule`, matched by the bus, so other signals never
/// wake the app.
///
/// # Errors
///
/// [`CallError::TimedOut`] after [`CALL_TIMEOUT`], the bus's error
/// classified otherwise.
pub async fn subscribe(
    connection: &Connection,
    rule: MatchRule<'static>,
) -> Result<MessageStream, CallError> {
    bounded(
        CALL_TIMEOUT,
        MessageStream::for_match_rule(rule, connection, None),
    )
    .await
}

//! The manager's signals that change what the unit lists show, followed on
//! the bus of a scope. The connection is the one the lists share, and it is
//! dropped when the stream ends, so the next follow connects again.

#[cfg(test)]
mod tests;

use futures_lite::StreamExt as _;
use futures_lite::future::Boxed;
use toolbox_plan::UnitScope;
use toolbox_state::services::is_listed_type;
use zbus::names::MemberName;
use zbus::{Connection, MatchRule, Message, MessageStream, OwnedObjectPath};

use super::{MANAGER_INTERFACE, MANAGER_PATH, ManagerProxy, SYSTEMD_DESTINATION};
use crate::bus::{CALL_TIMEOUT, CallError, bounded, forget_shared, shared, subscribe};

/// The manager's signals that change what the lists show.
///
/// A unit loaded or gone, a job's end (a start, stop or restart), changed
/// unit files and a reload. Property changes of single units, which
/// transient scopes and timers send all the time, list nothing.
pub const RELISTING: [&str; 5] = [
    "UnitNew",
    "UnitRemoved",
    "JobRemoved",
    "UnitFilesChanged",
    "Reloading",
];

/// Called for each signal that relists.
pub type OnSignal = Box<dyn FnMut() + Send>;

pub trait UnitSignals: Send + Sync {
    /// Subscribes to the relisting signals of `scope` and calls `on_signal`
    /// for each one, until the bus drops the subscription.
    ///
    /// # Errors
    ///
    /// The failure to reach the bus or to subscribe, classified.
    fn follow(&self, scope: UnitScope, on_signal: OnSignal) -> Boxed<Result<(), CallError>>;
}

#[derive(Clone, Copy, Debug)]
pub struct SystemUnitSignals;

impl UnitSignals for SystemUnitSignals {
    fn follow(&self, scope: UnitScope, on_signal: OnSignal) -> Boxed<Result<(), CallError>> {
        Box::pin(async move {
            let ended = follow(scope, on_signal).await;
            forget_shared(scope);

            ended
        })
    }
}

async fn follow(scope: UnitScope, mut on_signal: OnSignal) -> Result<(), CallError> {
    let connection = shared(scope).await?;

    bounded(CALL_TIMEOUT, async {
        ManagerProxy::new(&connection).await?.subscribe().await
    })
    .await?;

    let [
        unit_new,
        unit_removed,
        job_removed,
        files_changed,
        reloading,
    ] = RELISTING;

    let mut signals = manager_signal(&connection, unit_new)
        .await?
        .or(manager_signal(&connection, unit_removed).await?)
        .or(manager_signal(&connection, job_removed).await?)
        .or(manager_signal(&connection, files_changed).await?)
        .or(manager_signal(&connection, reloading).await?);

    on_signal();
    while let Some(signal) = signals.next().await {
        if !signal.is_ok_and(|signal| tells_an_unlisted_unit(&signal)) {
            on_signal();
        }
    }

    Ok(())
}

/// Whether `signal` names a unit of a type the lists leave out. Every login,
/// cron job and started app makes such a scope.
fn tells_an_unlisted_unit(signal: &Message) -> bool {
    let body = signal.body();
    let unit = match signal.header().member().map(MemberName::as_str) {
        Some("UnitNew" | "UnitRemoved") => body
            .deserialize::<(String, OwnedObjectPath)>()
            .map(|(unit, _path)| unit),
        Some("JobRemoved") => body
            .deserialize::<(u32, OwnedObjectPath, String, String)>()
            .map(|(_id, _job, unit, _result)| unit),
        _ => return false,
    };

    unit.is_ok_and(|unit| !is_listed_type(&unit))
}

async fn manager_signal(
    connection: &Connection,
    member: &'static str,
) -> Result<MessageStream, CallError> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(SYSTEMD_DESTINATION)
        .path(MANAGER_PATH)
        .interface(MANAGER_INTERFACE)
        .member(member)
        .build()
        .map_err(CallError::from)?;

    subscribe(connection, rule).await
}

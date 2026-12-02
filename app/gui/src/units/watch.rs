//! Live updates: one watcher per bus asks for a fresh list whenever the
//! set of units or their files change.
//!
//! Without a bus the page still lists on request, only live updates wait
//! for the bus to come back. The watchers start once a page that shows
//! units opened.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::time::Instant;
use toolbox_plan::UnitScope;
use toolbox_system::CallError;
use toolbox_system::systemd::UnitSignals;

use super::UnitRequests;
use crate::spawn::spawn_logged;

/// Live updates retry this long between attempts, doubling each time.
const FIRST_RETRY: Duration = Duration::from_secs(1);
const MAX_RETRY: Duration = Duration::from_secs(30);
/// A stream that lived this long was a working connection, so its end is
/// a new outage: the waits start short again and it is reported once more.
/// Twice the longest wait, so a bus that drops every stream soon after it
/// connects keeps the long waits and stays quiet.
const HEALTHY: Duration = Duration::from_secs(60);

#[derive(Debug)]
struct Backoff {
    next: Duration,
    reported: bool,
}

impl Default for Backoff {
    fn default() -> Self {
        Self {
            next: FIRST_RETRY,
            reported: false,
        }
    }
}

impl Backoff {
    /// After a stream that ran for `ran`: the wait before the next one,
    /// and whether this end repeats an outage already reported.
    fn after(&mut self, ran: Duration) -> (Duration, bool) {
        if ran >= HEALTHY {
            *self = Self::default();
        }

        let step = (self.next, self.reported);
        self.next = (self.next * 2).min(MAX_RETRY);
        self.reported = true;
        step
    }
}

/// Starts a watcher for each bus, which waits for the first page that
/// shows units. They run as long as the app.
pub fn spawn(runtime: &Handle, requests: &UnitRequests, signals: &Arc<dyn UnitSignals>) {
    for scope in [UnitScope::System, UnitScope::User] {
        let requests = requests.clone();
        let signals = Arc::clone(signals);
        spawn_logged(runtime, "unit watch", async move {
            requests.opened().await;
            let kind = scope.into_str();
            watch_with(
                || live(scope, requests.clone(), Arc::clone(&signals)),
                |ended| match ended {
                    Ok(()) => format!("the {kind} unit signals ended, watching again"),
                    Err(error) => {
                        format!("no live updates for the {kind} units ({error}), retrying")
                    }
                },
                // The stream broke on a stale list, so ask for a fresh one.
                || requests.refresh(scope),
            )
            .await;
        });
    }
}

/// Follows `live` again after each end, waiting with the backoff between.
/// `note` words an end for the log and `after_end` runs before the wait.
pub(crate) async fn watch_with<F, S, N, A>(mut live: F, note: N, mut after_end: A)
where
    F: FnMut() -> S,
    S: Future<Output = Result<(), CallError>>,
    N: Fn(&Result<(), CallError>) -> String,
    A: FnMut(),
{
    let mut backoff = Backoff::default();

    loop {
        let started = Instant::now();
        let ended = live().await;
        let (wait, repeat) = backoff.after(started.elapsed());
        let note = note(&ended);

        // tracing takes no level from a variable.
        if repeat {
            tracing::debug!("{note}");
        } else {
            tracing::warn!("{note}");
        }

        after_end();
        tokio::time::sleep(wait).await;
    }
}

/// One live stream from the signals port: each signal asks for a fresh
/// list, so a reconnect never shows stale units.
async fn live(
    scope: UnitScope,
    requests: UnitRequests,
    signals: Arc<dyn UnitSignals>,
) -> Result<(), CallError> {
    signals
        .follow(scope, Box::new(move || requests.refresh(scope)))
        .await
}

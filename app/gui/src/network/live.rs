//! Live interface cards: NetworkManager's property signals ask for a fresh
//! read, and a burst of them settles into one read.

use core::time::Duration;
use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::Notify;
use toolbox_system::{NetworkActions, follow_property_changes};

use super::jobs::{Landed, cards_or_none};
use crate::spawn::spawn_logged;
use crate::units::watch_with;
use crate::waking::Waking;

/// A burst of signals waits this long, so one read answers all of them.
const SETTLE: Duration = Duration::from_millis(500);

/// Starts the watcher, which runs as long as the app and sends each read
/// of the cards to `answers`.
pub fn spawn(runtime: &Handle, actions: Arc<dyn NetworkActions>, answers: Waking<Landed>) {
    let changed = Arc::new(Notify::new());
    spawn_logged(runtime, "network watch", watch(Arc::clone(&changed)));
    spawn_logged(runtime, "network read", reread(changed, actions, answers));
}

/// Follows the signals and waits again after each stream's end, with the
/// units' backoff. A permit of `changed` is kept while a read runs, so a
/// signal in between asks for one more read.
async fn watch(changed: Arc<Notify>) {
    watch_with(
        || follow_property_changes(|| changed.notify_one()),
        |ended| match ended {
            Ok(()) => "the network signals ended, watching again".to_owned(),
            Err(error) => format!("no live updates for the interface cards ({error}), retrying"),
        },
        // A stream that ended may have missed a change, so the cards are read again.
        || changed.notify_one(),
    )
    .await;
}

async fn reread(changed: Arc<Notify>, actions: Arc<dyn NetworkActions>, answers: Waking<Landed>) {
    loop {
        changed.notified().await;
        tokio::time::sleep(SETTLE).await;

        let cards = cards_or_none(actions.interface_cards().await);
        answers.send(Landed::Interfaces(cards));
    }
}

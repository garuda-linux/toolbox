//! A read of the accounts failed while a change to them waits.

use std::sync::Arc;

use parking_lot::Mutex;
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_core::domains::RemovedUsers;
use toolbox_core::features::GuardHold;
use toolbox_core::testing::Queue as _;
use toolbox_plan::{HomeFolder, UserName};
use toolbox_services::testing::until;
use toolbox_state::Snapshot;
use toolbox_state::accounts::{Accounts, CurrentUser};
use toolbox_state::probes::{FailedProbes, Probe};

use super::settle::{gated, land_first_read};
use super::{launch, send};
use crate::app::{Setup, SystemPorts};
use crate::command::AppCommand;
use crate::queue::Queue;
use crate::shell::HoldReason;

fn unread() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(FailedProbes::new([Probe::Accounts]));
    snapshot
}

/// A system without the account to remove, so a guard that runs drops the
/// change.
fn read() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(FailedProbes::default());
    snapshot.insert(Accounts::default());
    snapshot.insert(CurrentUser(UserName::new("ada").unwrap()));
    snapshot
}

#[test]
fn unread_accounts_hold_apply_until_read_again_checks_the_change() {
    let mut changes = ChangeSet::default();
    changes.want::<RemovedUsers>(
        UserName::new("grace").unwrap(),
        HomeFolder::Keep.into(),
        &Snapshot::default(),
    );

    let runtime = Runtime::new().unwrap();
    let state = Arc::new(Mutex::new(unread()));
    let probed = Arc::clone(&state);
    let (release, snapshot) = gated(&runtime, move || probed.lock().clone());
    let mut harness = launch(Setup {
        queue: Queue::restored_in_memory(changes),
        system: SystemPorts {
            snapshot: Some(snapshot),
            ..SystemPorts::default()
        },
        ..Setup::default()
    });

    land_first_read(&mut harness, &release);
    assert_eq!(
        harness.state().apply_held(),
        Some(HoldReason::Guard(GuardHold::AccountsUnread))
    );
    assert_eq!(harness.state().queue.changes().len(), 1);

    *state.lock() = read();
    send(&mut harness, AppCommand::ReadSystem);
    release.send(()).unwrap();
    until("the held change was never checked", || {
        harness.step();
        harness.state().queue.changes().is_empty()
    });
    assert_eq!(harness.state().apply_held(), None);
}

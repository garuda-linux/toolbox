use core::sync::atomic::AtomicBool;
use std::collections::BTreeMap;
use std::sync::Arc;

use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_core::domains::{AurPackages, AurWish, RemovedUsers};
use toolbox_core::features::maintenance::{Task, queue};
use toolbox_core::features::packages::aur::AurNames;
use toolbox_core::testing::Queue as _;
use toolbox_plan::{HomeFolder, Toggle, Upgrader, UserName};
use toolbox_services::queue::Queue;
use toolbox_services::testing::until;
use toolbox_state::Snapshot;
use toolbox_state::accounts::Accounts;
use toolbox_state::probes::FailedProbes;
use toolbox_system::{LockError, LockSource};

use super::launch;
use super::settle::{cowsay, system};
use crate::app::{PagePorts, Setup};
use crate::users::UsersSetup;

struct NoLocks;

impl LockSource for NoLocks {
    fn locks(&self, _cancel: &Arc<AtomicBool>) -> Result<BTreeMap<UserName, Toggle>, LockError> {
        Ok(BTreeMap::new())
    }
}

#[test]
fn a_user_gone_before_the_removal_ran_is_named_with_the_home_folder() {
    let runtime = Runtime::new().unwrap();
    let mut changes = ChangeSet::default();
    changes.want::<RemovedUsers>(
        UserName::new("gt-gone").unwrap(),
        HomeFolder::Delete.into(),
        &Snapshot::default(),
    );

    let mut harness = launch(Setup {
        queue: Queue::restored_in_memory(changes),
        pages: PagePorts {
            users: Some(UsersSetup {
                runtime: runtime.handle().clone(),
                locks: Arc::new(NoLocks),
            }),
            ..PagePorts::default()
        },
        ..Setup::default()
    });

    let mut seen = Snapshot::default();
    seen.insert(Accounts::default());
    let ctx = harness.ctx.clone();
    harness.state_mut().seen = Arc::new(seen);
    harness.state_mut().meet_queue(&ctx);

    until("the home folder was never looked for", || {
        harness.step();
        !harness.state().toasts.texts().is_empty()
    });

    assert_eq!(
        harness.state().toasts.texts(),
        [
            "gt-gone was removed already. There is no /home/gt-gone to delete, a home folder elsewhere would still be there."
        ]
    );
    assert!(harness.state().queue.changes().is_empty());
}

#[test]
fn a_build_that_can_no_longer_run_is_named_with_its_reason() {
    let mut seen = system(&[]);
    seen.insert(AurNames::default());
    let mut changes = ChangeSet::default();
    changes.want::<AurPackages>(cowsay(), AurWish::Waiting, &seen);
    let mut harness = launch(Setup {
        queue: Queue::restored_in_memory(changes),
        ..Setup::default()
    });

    let ctx = harness.ctx.clone();
    harness.state_mut().seen = Arc::new(seen);
    harness.state_mut().meet_queue(&ctx);

    assert_eq!(
        harness.state().toasts.texts(),
        [
            "Taken out of the queue: Build and install cowsay from the AUR. cowsay is no longer in the AUR."
        ]
    );
}

#[test]
fn an_update_that_runs_with_another_program_is_told_once() {
    let mut changes = ChangeSet::default();
    let garuda_update = Task::UpgradeSystem {
        upgrader: Upgrader::GarudaUpdate,
    };

    queue(
        garuda_update,
        Toggle::On,
        &mut changes,
        &Snapshot::default(),
    );

    let mut harness = launch(Setup {
        queue: Queue::restored_in_memory(changes),
        ..Setup::default()
    });

    let mut seen = system(&["pacman".parse().unwrap()]);
    seen.insert(FailedProbes::default());
    let ctx = harness.ctx.clone();
    harness.state_mut().seen = Arc::new(seen);
    harness.state_mut().meet_queue(&ctx);
    harness.state_mut().meet_queue(&ctx);

    assert_eq!(
        harness.state().toasts.texts(),
        ["The update now runs with pacman, as garuda-update is no longer installed."]
    );
    assert_eq!(harness.state().queue.changes().len(), 1);
}

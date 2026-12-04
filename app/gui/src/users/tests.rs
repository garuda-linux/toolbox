use core::sync::atomic::{AtomicUsize, Ordering};
use core::time::Duration;
use std::collections::BTreeMap;
use std::sync::Arc;

use tokio::runtime::Runtime;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::users::run::{PageRun, RunKind, RunPhase};
use toolbox_plan::{Toggle, UserName};
use toolbox_services::locks::Locks;
use toolbox_state::Snapshot;
use toolbox_system::pkexec::Refusal;
use toolbox_system::{LockError, LockSource};

use super::{Users, UsersSetup};
use crate::command::AppCommand;
use crate::page::PageId;
use crate::page_service::{Answer, PageService as _};
use crate::testing::until;

struct Helper {
    refuse: bool,
    reads: AtomicUsize,
}

impl LockSource for Helper {
    fn locks(&self) -> Result<BTreeMap<UserName, Toggle>, LockError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.refuse {
            return Err(LockError::Refused(Refusal::Dismissed));
        }

        Ok(BTreeMap::from([(name("ada"), Toggle::On)]))
    }
}

fn name(text: &str) -> UserName {
    UserName::new(text).unwrap()
}

fn users(refuse: bool) -> (Runtime, Arc<Helper>, Users) {
    let runtime = Runtime::new().unwrap();
    let helper = Arc::new(Helper {
        refuse,
        reads: AtomicUsize::new(0),
    });

    let setup = UsersSetup {
        runtime: runtime.handle().clone(),
        locks: Arc::<Helper>::clone(&helper),
    };

    let users = Users::new(Some(setup), egui::Context::default());
    (runtime, helper, users)
}

/// Whether new lock flags ask to join the snapshot again. Home is in
/// view, so nothing opens the page.
fn take(users: &mut Users) -> bool {
    users.take(PageId::Home, &Snapshot::default()) == [AppCommand::Answer(Answer::Recombine)]
}

fn settle(users: &mut Users) {
    until("the flags never changed", || take(users));
}

#[test]
fn nothing_is_asked_before_the_page_opens() {
    let (_runtime, helper, mut users) = users(false);

    users.plan_finished(PlanEnd::Succeeded);
    std::thread::sleep(Duration::from_millis(50));

    assert!(!take(&mut users));
    assert_eq!(*users.locks(), Locks::NotAsked);
    assert_eq!(helper.reads.load(Ordering::SeqCst), 0);
}

#[test]
fn opening_asks_once_and_the_flags_reach_the_snapshot() {
    let (_runtime, helper, mut users) = users(false);

    users.open();
    assert_eq!(*users.locks(), Locks::Loading);
    settle(&mut users);
    users.open();

    assert_eq!(users.locks().of(&name("ada")), Some(Toggle::On));
    assert!(users.flags().is_some());
    assert_eq!(helper.reads.load(Ordering::SeqCst), 1);
}

#[test]
fn a_refused_read_leaves_the_flags_unknown() {
    let (_runtime, _helper, mut users) = users(true);

    users.open();
    until("the locks were never read", || {
        take(&mut users);
        *users.locks() != Locks::Loading
    });

    assert_eq!(*users.locks(), Locks::Refused(Refusal::Dismissed));
    assert_eq!(users.flags(), None);
}

#[test]
fn a_run_takes_the_outcome_of_the_next_plan() {
    let mut users = Users::default();

    users.started(RunKind::Password, name("ada"));
    users.plan_started();
    users.plan_finished(PlanEnd::Failed);

    assert_eq!(
        *users.run(),
        PageRun::Run {
            kind: RunKind::Password,
            user: name("ada"),
            phase: RunPhase::Failed,
        }
    );

    users.dismiss_run();

    assert_eq!(*users.run(), PageRun::None);
}

#[test]
fn a_refused_run_is_not_reported_as_done() {
    let mut users = Users::default();

    users.started(RunKind::Password, name("ada"));
    users.plan_refused();
    users.plan_finished(PlanEnd::Succeeded);

    assert_eq!(*users.run(), PageRun::None);
}

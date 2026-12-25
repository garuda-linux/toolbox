//! A read of the accounts failed after changes to them were queued.

use toolbox_core::ChangeSet;
use toolbox_core::domains::RemovedUsers;
use toolbox_core::features::{Guard, Refusal};
use toolbox_core::testing::Queue as _;
use toolbox_plan::{HomeFolder, UserName};
use toolbox_state::Snapshot;
use toolbox_state::accounts::{AccountLockFlags, Accounts, CurrentUser, User};
use toolbox_state::probes::{FailedProbes, Probe};
use toolbox_text::plain;

use crate::queue::{Dropped, Queue};

fn name(name: &str) -> UserName {
    UserName::new(name).unwrap()
}

fn account(user: &str, uid: u32) -> User {
    User {
        name: name(user),
        uid,
        gid: uid,
        gecos: plain(""),
        home: Err(plain("")),
        shell: Err(plain("")),
    }
}

fn read(own: &str) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(FailedProbes::default());
    snapshot.insert(CurrentUser(name(own)));
    snapshot.insert(AccountLockFlags::default());
    snapshot.insert(Accounts {
        users: vec![account("ada", 1000), account("grace", 1001)],
        groups: Vec::new(),
    });
    snapshot
}

fn unread() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(FailedProbes::new([Probe::Accounts]));
    snapshot
}

fn removes_grace() -> ChangeSet {
    let mut changes = ChangeSet::default();
    changes.want::<RemovedUsers>(name("grace"), HomeFolder::Keep.into(), &read("ada"));
    changes
}

/// A page queued the removal and it met its guards already, or it came
/// from the file.
#[test]
fn a_failed_read_holds_the_queue_until_a_good_one() {
    for mut queue in [
        Queue::in_memory(removes_grace()),
        Queue::restored_in_memory(removes_grace()),
    ] {
        assert_eq!(queue.meet(&unread()), []);
        assert_eq!(queue.changes().len(), 1);
        assert_eq!(
            queue.plan().unwrap_err(),
            Refusal::GuardsWaiting {
                guard: Guard::Users
            }
        );

        assert_eq!(queue.meet(&read("ada")), []);
        assert_eq!(queue.ready(), Ok(()));
    }
}

#[test]
fn the_good_read_checks_what_was_held() {
    let mut queue = Queue::in_memory(removes_grace());

    assert_eq!(queue.meet(&unread()), []);
    let dropped = queue.meet(&read("grace"));

    assert!(matches!(&*dropped, [Dropped::Rejected(_)]), "{dropped:?}");
    assert!(queue.changes().is_empty());
}

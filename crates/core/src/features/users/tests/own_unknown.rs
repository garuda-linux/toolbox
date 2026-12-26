//! With the probe over and no name for the own account, the page refuses
//! each change that could hit it.

use toolbox_plan::{HomeChange, HomeDirectory, HomeFiles, HomeFolder, Toggle};
use toolbox_state::accounts::{Accounts, CurrentUser};
use toolbox_state::probes::{FailedProbes, Probe};

use super::super::home::{check_home, home_movable};
use super::super::{Refusal, membership_allowed, remove_user, set_groups, set_locked};
use super::admins::with_admins;
use super::{groups, queued};
use crate::domains::Groups;
use crate::test_support::{membership, user_name};
use crate::{ChangeSet, Snapshot};

/// Two admins, and the probe is over without a name for the own account. With
/// no failed probe it has none in `/etc/passwd`, as one from LDAP.
pub(super) fn own_account_unknown(failed: &[Probe]) -> Snapshot {
    let mut snapshot = Snapshot::default();
    let admins = with_admins("wheel", &["ada", "grace"]);

    snapshot.insert(admins.part::<Accounts>().unwrap().clone());
    snapshot.insert(FailedProbes::new(failed.iter().copied()));
    snapshot
}

fn both() -> [Snapshot; 2] {
    [
        own_account_unknown(&[]),
        own_account_unknown(&[Probe::User]),
    ]
}

#[test]
fn what_could_hit_the_own_account_is_refused() {
    let grace = user_name("grace");
    let home = HomeChange {
        home: HomeDirectory::new("/srv/grace").unwrap(),
        files: HomeFiles::Leave,
        from: None,
    };

    for snapshot in both() {
        let mut changes = ChangeSet::default();
        let leave = membership("grace", "wheel");

        let refused = [
            remove_user(&grace, HomeFolder::Keep, &mut changes, &snapshot),
            membership_allowed(&leave, Toggle::Off, &changes, &snapshot),
            set_groups(&grace, &groups(&["makers"]), &mut changes, &snapshot),
            set_locked(&grace, Toggle::On, None, &mut changes, &snapshot),
            home_movable(&grace, &snapshot),
            check_home(&grace, &home, &changes, &snapshot),
        ];

        assert_eq!(refused, [Err(Refusal::OwnAccountUnknown); 6]);
        assert!(changes.is_empty(), "{changes:?}");
    }
}

#[test]
fn what_cannot_hit_it_is_still_queued() {
    let grace = user_name("grace");

    for snapshot in both() {
        let mut changes = ChangeSet::default();
        let kept = groups(&["wheel", "audio"]);

        set_groups(&grace, &kept, &mut changes, &snapshot).unwrap();
        set_locked(&grace, Toggle::Off, None, &mut changes, &snapshot).unwrap();

        assert_eq!(
            queued(&changes),
            ["groups grace makers", "account-locks grace"]
        );
    }
}

/// Only a member can lose the rights of the group.
#[test]
fn a_queued_join_of_an_admin_group_can_be_taken_back() {
    let mut snapshot = own_account_unknown(&[]);
    let admins = with_admins("wheel", &["ada"]);
    snapshot.insert(admins.part::<Accounts>().unwrap().clone());

    let join = membership("grace", "wheel");
    let mut changes = ChangeSet::default();
    changes.want::<Groups>(join.clone(), Toggle::On, &snapshot);

    assert_eq!(
        membership_allowed(&join, Toggle::Off, &changes, &snapshot),
        Ok(())
    );
}

#[test]
fn before_the_first_probe_nothing_is_refused_for_it() {
    let mut snapshot = Snapshot::default();
    let probed = own_account_unknown(&[]);
    let mut changes = ChangeSet::default();

    snapshot.insert(probed.part::<Accounts>().unwrap().clone());

    assert_eq!(home_movable(&user_name("grace"), &snapshot), Ok(()));
    remove_user(
        &user_name("grace"),
        HomeFolder::Keep,
        &mut changes,
        &snapshot,
    )
    .unwrap();
}

#[test]
fn a_known_own_account_is_named_by_its_own_refusal() {
    let mut snapshot = own_account_unknown(&[]);
    snapshot.insert(CurrentUser(user_name("ada")));

    assert_eq!(
        home_movable(&user_name("ada"), &snapshot),
        Err(Refusal::CurrentUserHome)
    );
    assert_eq!(home_movable(&user_name("grace"), &snapshot), Ok(()));
}

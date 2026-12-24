//! The queued changes of an account that leave the queue with another.

use toolbox_plan::{GroupName, UserName};
use toolbox_state::accounts::Accounts;

use super::rows::queued_memberships;
use crate::domains::{AccountLocks, FullNames, Groups, HomeFolders, LoginShells, NewGroups};
use crate::{ChangeSet, Snapshot};

/// Takes back the memberships of each new group `before` queued and
/// `changes` does not any more, unless the group exists by now.
pub fn follow(before: &ChangeSet, changes: &mut ChangeSet, snapshot: &Snapshot) {
    for (group, _) in before.queued_iter::<NewGroups>() {
        let exists = snapshot
            .part::<Accounts>()
            .is_some_and(|accounts| accounts.group(group).is_some());

        if !exists && changes.wish::<NewGroups>(group).is_none() {
            forget_group(group, changes);
        }
    }
}

pub(super) fn forget_user(user: &UserName, changes: &mut ChangeSet) {
    for (membership, _) in queued_memberships(changes) {
        if membership.user == *user {
            changes.remove::<Groups>(&membership);
        }
    }

    changes.remove::<LoginShells>(user);
    changes.remove::<FullNames>(user);
    changes.remove::<HomeFolders>(user);
    changes.remove::<AccountLocks>(user);
}

pub(super) fn forget_group(group: &GroupName, changes: &mut ChangeSet) {
    for (membership, _) in queued_memberships(changes) {
        if membership.group == *group {
            changes.remove::<Groups>(&membership);
        }
    }
}

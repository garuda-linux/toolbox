//! The guards of restored account changes.

use toolbox_plan::GroupName;
use toolbox_state::accounts::{AccountLockFlags, CurrentUser};

use super::guards::{lockable, removable, removable_group, takes_last_admin};
use super::home::check_home;
use super::{Accounts, Refusal, accounts, editable, listed_shell, membership_ruled};
use crate::domains::{
    AccountLocks, FullNames, Groups, HomeFolders, LoginShells, NewGroups, RemovedGroups,
    RemovedUsers,
};
use crate::features::packages::queue::brings_packages;
use crate::features::{Rejected, Why, reject, reject_refused};
use crate::{ChangeSet, Snapshot};

/// Drops every queued removal, leave and account detail the page would
/// refuse. The locks wait for their flags in [`recheck_locks`].
///
/// `None` without the account files or the current user: nothing can be
/// checked then and everything stays.
pub fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<Rejected>> {
    let accounts = accounts(snapshot).ok()?;
    snapshot.part::<CurrentUser>()?;

    let mut dropped = removals(changes, snapshot);
    dropped.extend(admin_leaves(changes, snapshot));
    dropped.extend(texts(changes, snapshot, accounts));
    Some(dropped)
}

fn removals(changes: &mut ChangeSet, snapshot: &Snapshot) -> Vec<Rejected> {
    let mut dropped = Vec::new();

    for (user, removal) in changes.queued::<RemovedUsers>() {
        // Its own removal would hide the user from the count of admins.
        let checked = changes.recheck::<RemovedUsers, _>(&user, |_, changes| {
            removable(&user, removal.home, changes, snapshot)
        });

        if let Err(refusal) = checked {
            let why = Why::of(refusal, user.as_str());
            dropped.push(reject::<RemovedUsers>(changes, &user, &removal, why));
        }
    }

    dropped
}

/// Drops the removals and admin-group leaves the lock flags now refuse,
/// then the queued locks the page would refuse.
///
/// `None` without the account files, the current user or the lock flags:
/// nothing can be checked then and all stays.
pub fn recheck_locks(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<Rejected>> {
    accounts(snapshot).ok()?;
    snapshot.part::<CurrentUser>()?;
    snapshot.part::<AccountLockFlags>()?;

    // A lock is easily undone and a removal is not, so where they compete
    // for the last unlocked admin the removal is the one dropped.
    let mut dropped = removals(changes, snapshot);
    dropped.extend(admin_leaves(changes, snapshot));
    dropped.extend(locks(changes, snapshot));
    Some(dropped)
}

/// Drops every queued membership and group removal the page would
/// refuse: root, an unknown user, a primary group, a system group. A
/// membership of an unknown group goes too, unless something queued may
/// create the group.
///
/// `None` without the account files.
pub fn recheck_groups(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<Rejected>> {
    let accounts = accounts(snapshot).ok()?;

    let mut dropped = memberships(changes, accounts, snapshot);
    dropped.extend(removed_groups(changes, accounts));
    Some(dropped)
}

fn memberships(changes: &mut ChangeSet, accounts: &Accounts, snapshot: &Snapshot) -> Vec<Rejected> {
    let mut dropped = Vec::new();

    for (membership, queued) in changes.queued::<Groups>() {
        // Counted as queued, a leave of an admin group takes itself for
        // the last admin's.
        let checked = changes.recheck::<Groups, _>(&membership, |wish, changes| {
            membership_ruled(&membership, *wish, changes, snapshot)?;

            if wish.is_on() && !will_exist(&membership.group, changes, accounts) {
                return Err(Refusal::UnknownGroup);
            }

            Ok(())
        });

        if let Err(refusal) = checked {
            // The text names the group only where its rule is the group's.
            let of_group = matches!(
                refusal,
                Refusal::PrimaryGroup | Refusal::SystemGroup | Refusal::UnknownGroup
            );

            let name = if of_group {
                membership.group.as_str()
            } else {
                membership.user.as_str()
            };

            let why = Why::of(refusal, name);
            dropped.push(reject::<Groups>(changes, &membership, &queued, why));
        }
    }

    dropped
}

/// Whether `group` exists or may exist once the queue ran. No database
/// tells which groups a package creates, so any queued install counts.
fn will_exist(group: &GroupName, changes: &ChangeSet, accounts: &Accounts) -> bool {
    accounts.group(group).is_some()
        || changes.wish::<NewGroups>(group).is_some()
        || brings_packages(changes)
}

fn removed_groups(changes: &mut ChangeSet, accounts: &Accounts) -> Vec<Rejected> {
    reject_refused::<RemovedGroups>(changes, |group, _, _| {
        let refusal = removable_group(group, accounts).err()?;
        Some(Why::of(refusal, group.as_str()))
    })
}

fn locks(changes: &mut ChangeSet, snapshot: &Snapshot) -> Vec<Rejected> {
    reject_refused::<AccountLocks>(changes, |user, wish, changes| {
        let refusal = lockable(user, *wish, changes, snapshot).err()?;
        Some(Why::of(refusal, user.as_str()))
    })
}

fn admin_leaves(changes: &mut ChangeSet, snapshot: &Snapshot) -> Vec<Rejected> {
    let mut dropped = Vec::new();

    for (membership, wish) in changes.queued::<Groups>() {
        if !membership.group.is_admin() || wish.is_on() {
            continue;
        }

        // Counted as a member again, the user shows as the last admin.
        let checked = changes.recheck::<Groups, _>(&membership, |_, changes| {
            if takes_last_admin(&membership.user, Some(&membership), changes, snapshot) {
                Err(Refusal::LastAdmin)
            } else {
                Ok(())
            }
        });

        if let Err(refusal) = checked {
            let why = Why::of(refusal, membership.user.as_str());
            dropped.push(reject::<Groups>(changes, &membership, &wish, why));
        }
    }

    dropped
}

/// Drops the account details the page would refuse: root, an unknown user,
/// a shell of a system account or one `/etc/shells` does not list, and a
/// home folder [`check_home`] refuses. Of two accounts queued for one
/// folder the second keeps it.
fn texts(changes: &mut ChangeSet, snapshot: &Snapshot, accounts: &Accounts) -> Vec<Rejected> {
    let shells = reject_refused::<LoginShells>(changes, |user, shell, _| {
        let refusal = match editable(user, accounts) {
            Err(refusal) => refusal,
            Ok(account) if !account.is_regular() => Refusal::OutsideUserRange,
            Ok(_) => listed_shell(shell, snapshot).err()?,
        };

        Some(Why::of(refusal, user.as_str()))
    });

    let names = reject_refused::<FullNames>(changes, |user, _, _| {
        let refusal = editable(user, accounts).err()?;
        Some(Why::of(refusal, user.as_str()))
    });

    let homes = reject_refused::<HomeFolders>(changes, |user, change, changes| {
        let refusal = check_home(user, change, changes, snapshot).err()?;
        Some(Why::of(refusal, user.as_str()))
    });

    shells.into_iter().chain(names).chain(homes).collect()
}

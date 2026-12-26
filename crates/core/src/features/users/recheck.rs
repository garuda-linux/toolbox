//! The guards of restored account changes.

use toolbox_plan::GroupName;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::probes::{Probe, Read};

use super::guards::{
    in_user_range, leave_ruled, lockable, membership_ruled, own_account, removable, removable_group,
};
use super::home::check_home;
use super::{Accounts, Refusal, accounts, editable, listed_shell};
use crate::domains::{
    AccountLocks, FullNames, Groups, HomeFolders, LoginShells, NewGroups, RemovedGroups,
    RemovedUsers,
};
use crate::features::missing::{Wait, ended, part_or_wait, part_or_why, reject_all};
use crate::features::packages::queue::brings_packages;
use crate::features::{ReadPart, ReadState, Rejected, Why, reject, reject_refused};
use crate::{ChangeSet, Snapshot};

/// Drops every queued removal, leave and account detail the page would
/// refuse. The locks wait for their flags in [`recheck_locks`]. On a system
/// without the account files every one goes, without the own account those
/// that could hit it.
///
/// # Errors
///
/// [`Wait`] while [`read_state`] tells of no good read.
pub fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Result<Vec<Rejected>, Wait> {
    let accounts = match account_files(snapshot)? {
        Ok(accounts) => accounts,
        Err(why) => {
            let mut dropped = reject_all::<RemovedUsers>(changes, &why);
            dropped.extend(reject_all::<Groups>(changes, &why));
            dropped.extend(reject_all::<LoginShells>(changes, &why));
            dropped.extend(reject_all::<FullNames>(changes, &why));
            dropped.extend(reject_all::<HomeFolders>(changes, &why));
            return Ok(dropped);
        }
    };

    ended(own_account(snapshot))?;

    let mut dropped = lost_admins(changes, snapshot);
    dropped.extend(texts(changes, snapshot, accounts));
    Ok(dropped)
}

/// A new group needs only the account files, so nothing drops it while they
/// are there.
///
/// # Errors
///
/// [`Wait`] before the first probe and while the account files could not be
/// read.
pub fn recheck_new_groups(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<Vec<Rejected>, Wait> {
    let files = part_or_wait(snapshot, accounts(snapshot).ok(), Probe::Accounts)?;

    Ok(match files {
        Ok(_) => Vec::new(),
        Err(why) => reject_all::<NewGroups>(changes, &why),
    })
}

/// Whether the account files or the name of the own account could not be
/// read. The next read may bring them, so the guards wait for it.
pub fn read_state(snapshot: &Snapshot) -> ReadState {
    let files = Read::of(snapshot, accounts(snapshot).ok(), &[Probe::Accounts]);

    if files == Read::Failed || own_account(snapshot) == Read::Failed {
        ReadState::Failed
    } else {
        ReadState::Waiting
    }
}

/// # Errors
///
/// [`Wait`] before the first probe and while [`read_state`] tells of a failed
/// read.
fn account_files(snapshot: &Snapshot) -> Result<Result<&Accounts, Why>, Wait> {
    if read_state(snapshot) == ReadState::Failed {
        return Err(Wait::Unread);
    }

    Ok(part_or_why(
        snapshot,
        accounts(snapshot).ok(),
        &[Probe::Accounts],
    )?)
}

/// Drops the removals and the leaves of an admin group the page would refuse.
fn lost_admins(changes: &mut ChangeSet, snapshot: &Snapshot) -> Vec<Rejected> {
    let mut dropped = removals(changes, snapshot);
    dropped.extend(admin_leaves(changes, snapshot));
    dropped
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
/// then the queued locks the page would refuse. On a system without the
/// account files every one goes. Without the own account the removals, leaves
/// and locks go, and what is left needs no flags.
///
/// # Errors
///
/// [`Wait`] as [`recheck`], and while the lock flags are not read.
pub fn recheck_locks(changes: &mut ChangeSet, snapshot: &Snapshot) -> Result<Vec<Rejected>, Wait> {
    if let Err(why) = account_files(snapshot)? {
        let mut dropped = reject_all::<RemovedUsers>(changes, &why);
        dropped.extend(reject_all::<Groups>(changes, &why));
        dropped.extend(reject_all::<AccountLocks>(changes, &why));
        return Ok(dropped);
    }

    let own = own_account(snapshot);
    ended(own)?;

    if own == Read::Known && snapshot.part::<AccountLockFlags>().is_none() {
        return Err(Wait::OnDemand(ReadPart::Locks));
    }

    // A lock is easily undone and a removal is not, so where they compete
    // for the last unlocked admin the removal is the one dropped.
    let mut dropped = lost_admins(changes, snapshot);
    dropped.extend(locks(changes, snapshot));
    Ok(dropped)
}

/// Drops every queued membership and group removal the page would
/// refuse: root, an unknown user, a primary group, a system group. A
/// membership of an unknown group goes too, unless something queued may
/// create the group. On a system without the account files every one goes.
///
/// # Errors
///
/// [`Wait`] as [`recheck`].
pub fn recheck_groups(changes: &mut ChangeSet, snapshot: &Snapshot) -> Result<Vec<Rejected>, Wait> {
    let accounts = match account_files(snapshot)? {
        Ok(accounts) => accounts,
        Err(why) => {
            let mut dropped = reject_all::<Groups>(changes, &why);
            dropped.extend(reject_all::<RemovedGroups>(changes, &why));
            return Ok(dropped);
        }
    };

    let mut dropped = memberships(changes, accounts, snapshot);
    dropped.extend(removed_groups(changes, accounts));
    Ok(dropped)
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
        if wish.is_on() || !membership.group.is_admin() {
            continue;
        }

        // Counted as a member again, the user shows as the last admin.
        let checked = changes.recheck::<Groups, _>(&membership, |_, changes| {
            leave_ruled(&membership, changes, snapshot)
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
        let refusal = editable(user, accounts)
            .and_then(in_user_range)
            .and_then(|()| listed_shell(shell, snapshot))
            .err()?;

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

//! The guards behind the page's refusals, shared by the clicks and by the
//! recheck of a restored queue.

use std::collections::BTreeSet;
use std::path::Path;

use toolbox_plan::{GroupName, HomeDirectory, HomeFolder, ShellPath, Toggle, UserName};
use toolbox_state::accounts::{AccountLockFlags, Accounts, CurrentUser, User};
use toolbox_state::parts::AvailableShells;
use toolbox_state::probes::{Probe, Read};

use super::home::lives_in;
use super::{ADMIN_GROUPS, Refusal, accounts, editable};
use crate::domains::{AccountLocks, Groups, HomeFolders, Membership, RemovedUsers};
use crate::{ChangeSet, Snapshot};

/// Whether `user` still is there once the queue is applied.
pub(super) fn stays(user: &UserName, changes: &ChangeSet) -> Result<(), Refusal> {
    if changes.wish::<RemovedUsers>(user).is_some() {
        Err(Refusal::UserLeaving)
    } else {
        Ok(())
    }
}

/// Whether `user` has a user id of people. The helper checks the same range
/// again.
pub(super) fn in_user_range(user: &User) -> Result<(), Refusal> {
    if user.is_regular() {
        Ok(())
    } else {
        Err(Refusal::OutsideUserRange)
    }
}

/// Whether `user` may get the membership `wish` in `groups`. An admin
/// group gives root through sudo, so only an account in the user ids of
/// people joins one, as in the helper. Staying is no join.
pub(super) fn joinable<'group>(
    user: &UserName,
    groups: impl IntoIterator<Item = &'group GroupName>,
    wish: Toggle,
    accounts: &Accounts,
) -> Result<(), Refusal> {
    let account = editable(user, accounts)?;
    let joins = wish.is_on()
        && groups
            .into_iter()
            .any(|group| group.is_admin() && !accounts.is_member(user, group));

    if joins {
        in_user_range(account)
    } else {
        Ok(())
    }
}

/// [`super::membership_allowed`] for a restored queue, which keeps a membership
/// beside the removal it came with.
pub(super) fn membership_ruled(
    membership: &Membership,
    wish: Toggle,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let accounts = accounts(snapshot)?;

    joinable(&membership.user, [&membership.group], wish, accounts)?;

    if accounts.is_primary(&membership.user, &membership.group) {
        return Err(Refusal::PrimaryGroup);
    }

    if wish.is_on() {
        Ok(())
    } else {
        leave_ruled(membership, changes, snapshot)
    }
}

/// Whether `membership` may end. In a group that is none of the admins'
/// nobody loses rights.
pub(super) fn leave_ruled(
    membership: &Membership,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    leavable(&membership.user, [&membership.group], snapshot)?;

    if takes_last_admin(&membership.user, Some(membership), changes, snapshot) {
        Err(Refusal::LastAdmin)
    } else {
        Ok(())
    }
}

/// Whether `user` may lose the rights `groups` give, as far as the own account
/// is concerned. Only a member has them, so a queued join can be taken back.
pub(super) fn leavable<'group>(
    user: &UserName,
    groups: impl IntoIterator<Item = &'group GroupName>,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let accounts = accounts(snapshot)?;
    let leaves = groups.into_iter().any(|group| {
        group.is_admin() && accounts.is_member(user, group) && !accounts.is_primary(user, group)
    });

    if leaves && own_account_unknown(snapshot) {
        Err(Refusal::OwnAccountUnknown)
    } else {
        Ok(())
    }
}

/// Whether `user` may be removed. A removal of `user` that is queued
/// already must be taken out first, or the user never counts as an admin.
///
/// # Errors
///
/// [`Refusal`] for root, the app's own user or while that is unknown, a
/// system account, an unknown user, the last member of [`ADMIN_GROUPS`] or a
/// folder to delete that is no [`HomeDirectory`] or holds the home of another
/// account.
pub(super) fn removable(
    user: &UserName,
    home: HomeFolder,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let accounts = accounts(snapshot)?;
    let account = editable(user, accounts)?;

    not_own(user, Refusal::CurrentUser, snapshot)?;

    if !account.is_regular() {
        return Err(Refusal::SystemAccount);
    }

    if takes_last_admin(user, None, changes, snapshot) {
        return Err(Refusal::LastAdmin);
    }

    if home == HomeFolder::Delete {
        let Ok(folder) = &account.home else {
            return Err(Refusal::HomeNotDeletable);
        };

        if holds_another(folder, user, accounts, changes) {
            return Err(Refusal::HomeHoldsAnother);
        }
    }

    Ok(())
}

/// Whether another account than `owner` lives in `folder` once the queue is
/// applied. userdel then removes the account, keeps the folder and fails.
fn holds_another(
    folder: &HomeDirectory,
    owner: &UserName,
    accounts: &Accounts,
    changes: &ChangeSet,
) -> bool {
    accounts
        .users
        .iter()
        .filter(|user| user.name != *owner)
        .filter_map(|user| {
            changes.wish::<HomeFolders>(&user.name).map_or_else(
                || lives_in(user),
                |change| Some(Path::new(change.home.as_str())),
            )
        })
        .any(|home| home.starts_with(folder.as_str()))
}

/// Whether the password of `user` may get the lock state `wish`.
///
/// # Errors
///
/// [`Refusal`] for root, an unknown user, an account outside the user ids
/// of people, locking the app's own user or while that is unknown, locking a
/// member of [`ADMIN_GROUPS`] while the admins cannot be told,
/// [`Refusal::LockStateUnknown`] while their lock flags cannot, or locking the
/// last of them.
pub(super) fn lockable(
    user: &UserName,
    wish: Toggle,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let accounts = accounts(snapshot)?;

    in_user_range(editable(user, accounts)?)?;

    if !wish.is_on() {
        return Ok(());
    }

    not_own(user, Refusal::CurrentUser, snapshot)?;

    let admin = in_admin_group(user, None, accounts, changes);

    if admin && admins_unknown(&admins_after(snapshot, accounts, changes, None), accounts) {
        return Err(Refusal::LastAdmin);
    }

    // Without the flags another admin may be locked already.
    if admin && snapshot.part::<AccountLockFlags>().is_none() {
        return Err(Refusal::LockStateUnknown);
    }

    if takes_last_admin(user, None, changes, snapshot) {
        return Err(Refusal::LastAdminLock);
    }

    Ok(())
}

pub(super) fn is_current(user: &UserName, snapshot: &Snapshot) -> bool {
    snapshot
        .part::<CurrentUser>()
        .is_some_and(|current| current.0 == *user)
}

/// `own` for the account the app runs for, and
/// [`Refusal::OwnAccountUnknown`] while any account may be that one.
pub(super) fn not_own(user: &UserName, own: Refusal, snapshot: &Snapshot) -> Result<(), Refusal> {
    if is_current(user, snapshot) {
        Err(own)
    } else if own_account_unknown(snapshot) {
        Err(Refusal::OwnAccountUnknown)
    } else {
        Ok(())
    }
}

/// An account from LDAP or sssd is absent, as `/etc/passwd` never names it.
pub(super) fn own_account(snapshot: &Snapshot) -> Read {
    Read::of(snapshot, snapshot.part::<CurrentUser>(), &[Probe::User])
}

/// Whether the probe is over and named no own account.
fn own_account_unknown(snapshot: &Snapshot) -> bool {
    matches!(own_account(snapshot), Read::Failed | Read::Absent)
}

/// The rule behind [`Refusal::LastAdmin`] and [`Refusal::LastAdminLock`]:
/// whether `user` losing the rights (leaving the admin group of `leaving`,
/// or with `None` going or getting a locked password) may leave nobody to
/// administer the system once the queue is applied. True for a member of an
/// admin group when no other admin stays or the admins cannot be told.
pub(super) fn takes_last_admin(
    user: &UserName,
    leaving: Option<&Membership>,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> bool {
    let Some(accounts) = snapshot.part::<Accounts>() else {
        return true;
    };

    if !in_admin_group(user, leaving, accounts, changes) {
        return false;
    }

    let admins = admins_after(snapshot, accounts, changes, None);

    if admins_unknown(&admins, accounts) {
        return true;
    }

    leaving.map_or_else(
        || admins.iter().all(|admin| admin == user),
        |membership| admins_after(snapshot, accounts, changes, Some(membership)).is_empty(),
    )
}

/// No admin is left to count, or `wheel` (the first of [`ADMIN_GROUPS`],
/// the group Arch's sudoers grants) is missing, so a group only the
/// sudoers file names may be the one that counts.
fn admins_unknown(admins: &BTreeSet<UserName>, accounts: &Accounts) -> bool {
    let [wheel, _] = &*ADMIN_GROUPS;
    admins.is_empty() || accounts.group(wheel).is_none()
}

/// Whether `user` is in the admin group of `only`, or in any of
/// [`ADMIN_GROUPS`], now or by a queued join.
fn in_admin_group(
    user: &UserName,
    only: Option<&Membership>,
    accounts: &Accounts,
    changes: &ChangeSet,
) -> bool {
    ADMIN_GROUPS
        .iter()
        .filter(|group| only.is_none_or(|membership| membership.group == **group))
        .any(|group| {
            accounts.is_member(user, group)
                || changes.wish::<Groups>(&Membership::new(user.clone(), group.clone()))
                    == Some(&Toggle::On)
        })
}

/// The members of [`ADMIN_GROUPS`] who can still log in once the queue is
/// applied: queued memberships counted, users queued for removal and
/// users whose password is locked then left out, and `leaving` counted
/// as left.
fn admins_after(
    snapshot: &Snapshot,
    accounts: &Accounts,
    changes: &ChangeSet,
    leaving: Option<&Membership>,
) -> BTreeSet<UserName> {
    accounts
        .users
        .iter()
        .map(|user| &user.name)
        .filter(|user| changes.wish::<RemovedUsers>(user).is_none())
        .filter(|user| !locked_after(user, changes, snapshot))
        .filter(|user| {
            ADMIN_GROUPS.iter().any(|group| {
                let membership = Membership::new((*user).clone(), group.clone());

                if leaving == Some(&membership) {
                    return false;
                }

                changes
                    .wish::<Groups>(&membership)
                    .map_or_else(|| accounts.is_member(user, group), |wish| wish.is_on())
            })
        })
        .cloned()
        .collect()
}

/// Whether the password of `user` is locked once the queue is applied.
/// Without the helper's flags only a queued lock counts, so removals and
/// leaves are counted by membership alone.
fn locked_after(user: &UserName, changes: &ChangeSet, snapshot: &Snapshot) -> bool {
    changes.wish::<AccountLocks>(user).map_or_else(
        || {
            snapshot
                .part::<AccountLockFlags>()
                .and_then(|flags| flags.is_locked(user))
                == Some(Toggle::On)
        },
        |wish| wish.is_on(),
    )
}

/// Whether `group` may be removed.
///
/// # Errors
///
/// [`Refusal`] for an unknown group, a system group, or the primary
/// group of a user.
pub(super) fn removable_group(group: &GroupName, accounts: &Accounts) -> Result<(), Refusal> {
    let entry = accounts.group(group).ok_or(Refusal::UnknownGroup)?;

    if entry.is_system() {
        return Err(Refusal::SystemGroup);
    }

    if accounts.is_primary_of_someone(group) {
        return Err(Refusal::PrimaryGroup);
    }

    Ok(())
}

/// Whether `/etc/shells` lists `shell`.
///
/// # Errors
///
/// [`Refusal::ShellNotListed`] when it does not, [`Refusal::ShellsUnread`]
/// when it could not be read.
pub(super) fn listed_shell(shell: &ShellPath, snapshot: &Snapshot) -> Result<(), Refusal> {
    let shells = snapshot.part::<AvailableShells>();

    if shells.is_some_and(|shells| shells.0.contains(shell)) {
        Ok(())
    } else if Read::of(snapshot, shells, &[Probe::AvailableShells]) == Read::Failed {
        Err(Refusal::ShellsUnread)
    } else {
        Err(Refusal::ShellNotListed)
    }
}

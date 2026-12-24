//! The Users and groups page: what may be changed, and how each click
//! becomes a queued change. Changes that carry a password do not queue,
//! they become a plan that runs at once (`now`).

pub mod account;
mod guards;
pub mod home;
pub mod input;
pub mod listing;
pub mod now;
mod partners;
mod recheck;
pub mod rows;
pub mod run;
#[cfg(test)]
mod tests;
pub mod view;

use std::collections::BTreeSet;
use std::sync::LazyLock;

use guards::{
    in_user_range, joinable, listed_shell, lockable, removable, removable_group, stays,
    takes_last_admin,
};
pub(super) use partners::follow;
use partners::{forget_group, forget_user};
pub(crate) use recheck::{recheck, recheck_groups, recheck_locks};
use toolbox_plan::{GroupMark, GroupName, HomeFolder, ShellPath, Toggle, UserName, UserRemoval};
use toolbox_state::accounts::{Accounts, User};

use crate::domains::{
    AccountLocks, Groups, LoginShells, Membership, NewGroups, RemovedGroups, RemovedUsers,
};
use crate::{ChangeSet, Queued, Snapshot};

/// The groups of [`toolbox_plan::ADMIN_GROUPS`]. A system whose last
/// member of all of them left could no longer be administered.
#[expect(clippy::expect_used, reason = "constant names, parsed by a test")]
pub static ADMIN_GROUPS: LazyLock<[GroupName; 2]> = LazyLock::new(|| {
    toolbox_plan::ADMIN_GROUPS.map(|name| GroupName::new(name).expect("a constant group name"))
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum Refusal {
    /// The account files could not be read.
    Unavailable,
    UnknownUser,
    UnknownGroup,
    /// Accounts with user id 0 are not changed here at all.
    Root,
    /// The account the app runs for cannot remove or lock itself.
    CurrentUser,
    /// The home folder of the account the app runs for cannot change
    /// while it runs programs.
    CurrentUserHome,
    /// Only accounts of people are removed.
    SystemAccount,
    /// Locks, passwords, login shells, home folder moves and joins of an admin
    /// group need a user id in [`toolbox_plan::PEOPLE`], as the helper checks
    /// again.
    OutsideUserRange,
    /// The last member of [`ADMIN_GROUPS`] keeps one of them.
    LastAdmin,
    /// The last member of [`ADMIN_GROUPS`] keeps a password to use them.
    LastAdminLock,
    /// An admin keeps a password to use the rights while it is unknown
    /// which other admins are locked.
    LockStateUnknown,
    /// A user cannot leave its primary group, and a group that is the
    /// primary group of a user cannot be removed.
    PrimaryGroup,
    SystemGroup,
    UserExists,
    GroupExists,
    /// `/etc/shells` does not list the shell.
    ShellNotListed,
    /// `/etc/shells` could not be read.
    ShellsUnread,
    /// An account already has the user id.
    UidInUse,
    /// The user id lies outside the range of the kind of account.
    UidOutOfRange,
    /// Another account lives in the folder.
    HomeTaken,
    /// The folder lies in the home folder of another person.
    HomeInsideAnother,
    HomeAroundAnother,
    HomeOverlapsOwn,
    /// The home folder is no [`toolbox_plan::HomeDirectory`], so it stays.
    HomeNotDeletable,
    HomeHoldsAnother,
    /// The account waits for its removal, which would undo the change.
    UserLeaving,
    /// The group waits for its removal.
    GroupLeaving,
    /// A new account or password, which runs at once, did not start, as
    /// another plan runs. Only the window says it.
    Busy,
}

/// The account files of `snapshot`.
///
/// # Errors
///
/// [`Refusal::Unavailable`] while no probe delivered them.
pub fn accounts(snapshot: &Snapshot) -> Result<&Accounts, Refusal> {
    snapshot.part::<Accounts>().ok_or(Refusal::Unavailable)
}

/// The account `name`, when the page may change it.
///
/// # Errors
///
/// [`Refusal::UnknownUser`] or [`Refusal::Root`].
pub fn editable<'accounts>(
    name: &UserName,
    accounts: &'accounts Accounts,
) -> Result<&'accounts User, Refusal> {
    let user = accounts.user(name).ok_or(Refusal::UnknownUser)?;

    if user.is_root() {
        Err(Refusal::Root)
    } else {
        Ok(user)
    }
}

/// Whether one membership may get the state `wish`.
///
/// A catalog toggle changes one group where the page's dialog sets all of
/// them, and meets the same guards. The group may not exist yet: the
/// package of a queued toggle creates it (`docker`).
///
/// # Errors
///
/// [`Refusal`] for root, an unknown user, the primary group, a system account
/// joining an admin group, the last admin leaving one of [`ADMIN_GROUPS`], or
/// an account or a group that waits for its removal.
pub(crate) fn membership_allowed(
    membership: &Membership,
    wish: Toggle,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    stays(&membership.user, changes)?;

    if changes.wish::<RemovedGroups>(&membership.group).is_some() {
        return Err(Refusal::GroupLeaving);
    }

    membership_ruled(membership, wish, changes, snapshot)
}

/// [`membership_allowed`] for a restored queue, which keeps a membership
/// beside the removal it came with.
fn membership_ruled(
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

    if !wish.is_on() && takes_last_admin(&membership.user, Some(membership), changes, snapshot) {
        return Err(Refusal::LastAdmin);
    }

    Ok(())
}

/// Queues the groups of `user` to become exactly `wanted` (beside its
/// primary group, which it cannot leave). Nothing changes when a guard
/// refuses.
///
/// # Errors
///
/// [`Refusal`] for root, an unknown user or group, a system account joining an
/// admin group, the last admin leaving the last of [`ADMIN_GROUPS`], or an
/// account or a group that waits for its removal.
pub fn set_groups(
    user: &UserName,
    wanted: &BTreeSet<GroupName>,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let accounts = accounts(snapshot)?;

    stays(user, changes)?;
    joinable(user, wanted, Toggle::On, accounts)?;

    if wanted
        .iter()
        .any(|group| changes.wish::<RemovedGroups>(group).is_some())
    {
        return Err(Refusal::GroupLeaving);
    }

    if wanted
        .iter()
        .any(|group| !group_exists_after(group, accounts, changes))
    {
        return Err(Refusal::UnknownGroup);
    }

    if !wanted.iter().any(GroupName::is_admin) && takes_last_admin(user, None, changes, snapshot) {
        return Err(Refusal::LastAdmin);
    }

    let known = accounts.groups.iter().map(|group| &group.name);

    for group in known.chain(wanted) {
        if accounts.is_primary(user, group) {
            continue;
        }

        changes.want::<Groups>(
            Membership::new(user.clone(), group.clone()),
            Toggle::from_on(wanted.contains(group)),
            snapshot,
        );
    }

    Ok(())
}

/// Queues locking or unlocking the password of `user`.
///
/// A second click on the same wish takes it back, and a wish the system already
/// fulfils (`known` is the flag the helper read, when it could) queues nothing.
///
/// # Errors
///
/// [`Refusal::UserLeaving`], and what the guard `lockable` refuses.
pub fn set_locked(
    user: &UserName,
    wish: Toggle,
    known: Option<Toggle>,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    stays(user, changes)?;
    lockable(user, wish, changes, snapshot)?;

    if changes.wish::<AccountLocks>(user) == Some(&wish) || known == Some(wish) {
        changes.remove::<AccountLocks>(user);
    } else {
        changes.want::<AccountLocks>(user.clone(), wish, snapshot);
    }

    Ok(())
}

/// Queues the removal of `user` and drops everything else queued for the
/// account: it would change an account that is about to go.
///
/// # Errors
///
/// What the guard `removable` refuses.
pub fn remove_user(
    user: &UserName,
    home: HomeFolder,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    removable(user, home, changes, snapshot)?;
    forget_user(user, changes);
    let account = accounts(snapshot)?.user(user).and_then(User::mark);
    changes.want::<RemovedUsers>(user.clone(), UserRemoval { home, account }, snapshot);
    Ok(())
}

pub fn keep_user(user: &UserName, changes: &mut ChangeSet) {
    changes.remove::<RemovedUsers>(user);
}

/// Queues a new group, or takes the queued removal of an existing one
/// back.
///
/// # Errors
///
/// As [`group_refusal`].
pub fn add_group(
    group: &GroupName,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    group_refusal(group, changes, snapshot)?;

    if changes.wish::<RemovedGroups>(group).is_some() {
        changes.remove::<RemovedGroups>(group);
        return Ok(());
    }

    changes.want::<NewGroups>(group.clone(), Queued, snapshot);
    Ok(())
}

/// Whether [`add_group`] would take `group`, without a change to the queue.
///
/// # Errors
///
/// [`Refusal`] for a group that exists or is queued as new.
pub fn group_refusal(
    group: &GroupName,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let accounts = accounts(snapshot)?;

    if changes.wish::<RemovedGroups>(group).is_some() {
        return Ok(());
    }

    if accounts.group(group).is_some() || changes.wish::<NewGroups>(group).is_some() {
        return Err(Refusal::GroupExists);
    }

    Ok(())
}

/// Queues the removal of `group`, or takes a queued new group back. The
/// memberships queued for it go too: gpasswd would fail on a group that
/// does not exist.
///
/// # Errors
///
/// [`Refusal`] for an unknown, a system or a primary group.
pub fn remove_group(
    group: &GroupName,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let accounts = accounts(snapshot)?;

    if changes.wish::<NewGroups>(group).is_some() {
        changes.remove::<NewGroups>(group);
        forget_group(group, changes);
        return Ok(());
    }

    removable_group(group, accounts)?;
    forget_group(group, changes);
    let gid = accounts.group(group).map(|entry| entry.gid);
    changes.want::<RemovedGroups>(group.clone(), GroupMark { gid }, snapshot);
    Ok(())
}

/// Queues `shell` as the login shell of `user`.
///
/// # Errors
///
/// [`Refusal`] for root, an unknown user, an account outside the user ids
/// of people or a shell `/etc/shells` does not list, as the helper does.
pub(crate) fn set_shell(
    user: &UserName,
    shell: ShellPath,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    stays(user, changes)?;
    in_user_range(editable(user, accounts(snapshot)?)?)?;

    listed_shell(&shell, snapshot)?;

    changes.want::<LoginShells>(user.clone(), shell, snapshot);
    Ok(())
}

/// The first of `groups` that does not exist once the queue is applied,
/// so a refusal can name it. `None` while the account files are unread.
pub fn missing_group<'groups>(
    groups: impl IntoIterator<Item = &'groups GroupName>,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Option<&'groups GroupName> {
    let accounts = snapshot.part::<Accounts>()?;

    groups
        .into_iter()
        .find(|group| !group_exists_after(group, accounts, changes))
}

/// Whether `group` exists once the queue is applied.
fn group_exists_after(group: &GroupName, accounts: &Accounts, changes: &ChangeSet) -> bool {
    if changes.wish::<RemovedGroups>(group).is_some() {
        return false;
    }

    accounts.group(group).is_some() || changes.wish::<NewGroups>(group).is_some()
}

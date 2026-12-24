//! New accounts and passwords never enter the queue, as that is shown, saved
//! to disk and restored.
//!
//! Each is a plan that runs at once, with the password inside the action where
//! no text form of the plan shows it.

use toolbox_plan::{
    AccountKind, GroupName, HomeFiles, NewHome, NewUser, NewUserParts, Password, Plan,
    PlannedAction, RootAction, UserName,
};

use super::guards::in_user_range;
use super::home::{check_uid, home_refusal};
use super::{Refusal, accounts, editable, listed_shell};
use crate::{ChangeSet, Snapshot};

/// What the add-user dialog collected, checked against the system.
///
/// # Errors
///
/// [`Refusal`] when a user or a group of that name exists (useradd makes
/// a group named like the user), the shell is not listed, a group is
/// unknown, or the user id or the home folder cannot be the account's.
/// Queued new groups do not count: this runs before the queue.
pub fn new_user(parts: NewUserParts, snapshot: &Snapshot) -> Result<NewUser, Refusal> {
    check_new_name(&parts.name, snapshot)?;

    if let Some(shell) = &parts.shell {
        listed_shell(shell, snapshot)?;
    }

    let accounts = accounts(snapshot)?;

    if parts
        .groups
        .iter()
        .any(|group| accounts.group(group).is_none())
    {
        return Err(Refusal::UnknownGroup);
    }

    check_uid(parts.uid, parts.kind, snapshot)?;

    if let NewHome::At(home) = &parts.home
        && let Some(refusal) =
            home_refusal(home, HomeFiles::Move, None, accounts, &ChangeSet::default())
    {
        return Err(refusal);
    }

    NewUser::new(parts).map_err(|_out_of_range| Refusal::UidOutOfRange)
}

/// # Errors
///
/// [`Refusal::UserExists`], [`Refusal::GroupExists`] or
/// [`Refusal::Unavailable`].
pub fn check_new_name(name: &UserName, snapshot: &Snapshot) -> Result<(), Refusal> {
    let accounts = accounts(snapshot)?;

    if accounts.user(name).is_some() {
        return Err(Refusal::UserExists);
    }

    let own_group_taken =
        GroupName::new(name.as_str()).is_ok_and(|group| accounts.group(&group).is_some());

    if own_group_taken {
        return Err(Refusal::GroupExists);
    }

    Ok(())
}

/// `useradd`, then `chpasswd` for a person: one plan, so a failed first
/// step keeps the second from running. A service account gets no password,
/// as a password would open a login to it.
#[must_use = "a plan does nothing until it is run"]
pub fn plan_add_user(user: NewUser, password: Option<Password>) -> Plan {
    let password = password
        .filter(|_| user.parts().kind == AccountKind::Person)
        .map(|password| {
            PlannedAction::Root(RootAction::SetPassword {
                user: user.parts().name.clone(),
                password: Some(password),
            })
        });

    Plan::new(
        core::iter::once(PlannedAction::Root(RootAction::CreateUser { user })).chain(password),
    )
}

/// Whether `user` may get a password, checked before one is asked for.
///
/// # Errors
///
/// [`Refusal`] for root, an unknown user or a system account.
pub fn password_settable(user: &UserName, snapshot: &Snapshot) -> Result<(), Refusal> {
    in_user_range(editable(user, accounts(snapshot)?)?)
}

/// # Errors
///
/// As [`password_settable`].
pub fn plan_set_password(
    user: &UserName,
    password: Password,
    snapshot: &Snapshot,
) -> Result<Plan, Refusal> {
    password_settable(user, snapshot)?;

    Ok(Plan::root(RootAction::SetPassword {
        user: user.clone(),
        password: Some(password),
    }))
}

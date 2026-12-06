//! The plans come from the same core rules the dialogs use.
//! Passwords go from the terminal or standard input into the plan and nowhere else.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::BTreeSet;

use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{
    AddUser, Confirm, EditUser, GroupArgs, GroupsCommand, PasswordArgs, PasswordSource, RemoveUser,
    UserArgs, UsersCommand,
};
use toolbox_cli::confirm::Prompt;
use toolbox_core::ChangeSet;
use toolbox_core::features::users::account::{AccountEdit, set_account};
use toolbox_core::features::users::now::{new_user, plan_add_user, plan_set_password};
use toolbox_core::features::users::{
    Refusal, accounts, add_group, remove_group, remove_user, set_groups, set_locked, view,
};
use toolbox_plan::{
    FullName, GroupName, HomeChange, HomeFiles, HomeFolder, Password, Plan, Toggle, UserName,
};
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;

use super::act::run;
use super::change::{Refused, fresh, why};
use super::terminal::{Terminal, wipe, without_line_end};
use super::{groups, system, users};
use crate::out::Out;

pub fn users_command(command: UsersCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let snapshot = system();
    match command {
        UsersCommand::List(list) => users(&list.read, list.all, &snapshot, out),
        UsersCommand::Add(args) => {
            let planned = add(
                &args,
                &snapshot,
                &mut Terminal::listening(out.settings().color, runtime.handle()),
            );

            run(planned, args.confirm, None, runtime, out)
        }
        UsersCommand::Edit(args) => run(edit(&args, &snapshot), args.confirm, None, runtime, out),
        UsersCommand::Password(args) => {
            let planned = password(
                &args,
                &snapshot,
                &mut Terminal::listening(out.settings().color, runtime.handle()),
            );

            run(planned, args.confirm, None, runtime, out)
        }
        UsersCommand::Lock(args) => {
            let read = || crate::root::locks(out.settings());
            let snapshot = with_lock_flags(&snapshot, Toggle::On, read);

            run(
                lock(&args, Toggle::On, &snapshot),
                args.confirm,
                None,
                runtime,
                out,
            )
        }
        UsersCommand::Unlock(args) => run(
            lock(&args, Toggle::Off, &snapshot),
            args.confirm,
            None,
            runtime,
            out,
        ),
        UsersCommand::Remove(args) => {
            let typed = args.delete_home.then(|| args.user.to_string());

            let planned = remove(&args, &snapshot);
            run(planned, args.confirm, typed.as_deref(), runtime, out)
        }
    }
}

pub fn groups_command(command: GroupsCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let snapshot = system();
    match command {
        GroupsCommand::List(list) => groups(&list, &snapshot, out),
        GroupsCommand::Add(args) => run(
            group(&args, Toggle::On, &snapshot),
            args.confirm,
            None,
            runtime,
            out,
        ),
        GroupsCommand::Remove(args) => run(
            group(&args, Toggle::Off, &snapshot),
            args.confirm,
            None,
            runtime,
            out,
        ),
    }
}

/// The account and its password, at once: the add-user dialog's rules.
///
/// # Errors
///
/// [`Refused`] for a bad or taken name, an unlisted shell, an unknown
/// group, no password or Ctrl+C at a password question.
pub fn add(args: &AddUser, snapshot: &Snapshot, prompt: &mut dyn Prompt) -> Result<Plan, Refused> {
    let name = args.user.clone();
    let full_name = match &args.full_name {
        Some(full_name) => full_name.clone(),
        None => full_name("")?,
    };

    let shell = args.shell.clone();
    let mut groups = args.groups.iter().cloned().collect::<BTreeSet<_>>();

    if args.admin {
        // The add-user dialog's Administrator switch, which a system
        // without the admin group does not offer.
        let admin = view::admin_group(snapshot, &ChangeSet::default())
            .ok_or_else(|| Refused::Rule(why::no_admin_group().into_owned()))?;

        groups.insert(admin.clone());
    }

    let user = new_user(name, full_name, shell, groups, snapshot).map_err(rule)?;
    let password = read_password(args.password, args.confirm, args.user.as_str(), prompt)?;

    Ok(plan_add_user(user, password))
}

/// Full name, login shell and groups, through the queue.
///
/// # Errors
///
/// [`Refused`] for an unknown user, a bad value or what the page refuses.
pub fn edit(args: &EditUser, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(|changes| edit_onto(args, snapshot, changes))
}

/// # Errors
///
/// As [`edit`].
pub fn edit_onto(
    args: &EditUser,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let user = &args.user;
    let wanted = wanted_groups(user, &args.add_groups, &args.remove_groups, snapshot)?;
    let account = AccountEdit {
        full_name: args.full_name.clone(),
        shell: args.shell.clone(),
        home: args.home.clone().map(|home| HomeChange {
            home,
            files: if args.move_files {
                HomeFiles::Move
            } else {
                HomeFiles::Leave
            },
        }),
    };

    set_account(user, account, changes, snapshot)
        .and_then(|()| {
            wanted.map_or(Ok(()), |wanted| {
                set_groups(user, &wanted, changes, snapshot)
            })
        })
        .map_err(|refusal| known_user(refusal, user, snapshot))
}

/// # Errors
///
/// [`Refused`] for root, an unknown user, no password or Ctrl+C.
pub fn password(
    args: &PasswordArgs,
    snapshot: &Snapshot,
    prompt: &mut dyn Prompt,
) -> Result<Plan, Refused> {
    // Checked before the question, so nobody types a password in vain.
    accounts(snapshot).map_err(rule)?;
    let password = read_password(args.password, args.confirm, args.user.as_str(), prompt)?;

    plan_set_password(&args.user, password, snapshot)
        .map_err(|refusal| known_user(refusal, &args.user, snapshot))
}

/// # Errors
///
/// [`Refused`] for an unknown user or what the page refuses.
pub fn lock(args: &UserArgs, locked: Toggle, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(|changes| lock_onto(args, locked, snapshot, changes))
}

/// `snapshot` with the lock flags of `read` for a lock, which waits for
/// them when it locks an admin. `queue apply` reads them the same way.
pub fn with_lock_flags(
    snapshot: &Snapshot,
    locked: Toggle,
    read: impl FnOnce() -> Option<AccountLockFlags>,
) -> Cow<'_, Snapshot> {
    if !locked.is_on() || snapshot.part::<AccountLockFlags>().is_some() {
        return Cow::Borrowed(snapshot);
    }

    let Some(flags) = read() else {
        return Cow::Borrowed(snapshot);
    };

    let mut joined = snapshot.clone();
    joined.insert(flags);
    Cow::Owned(joined)
}

/// # Errors
///
/// As [`lock`].
pub fn lock_onto(
    args: &UserArgs,
    locked: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    set_locked(&args.user, locked, None, changes, snapshot)
        .map_err(|refusal| known_user(refusal, &args.user, snapshot))
}

/// # Errors
///
/// [`Refused`] for an unknown user, root or the user running this.
pub fn remove(args: &RemoveUser, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(|changes| remove_onto(args, snapshot, changes))
}

/// # Errors
///
/// As [`remove`].
pub fn remove_onto(
    args: &RemoveUser,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let home = if args.delete_home {
        HomeFolder::Delete
    } else {
        HomeFolder::Keep
    };

    remove_user(&args.user, home, changes, snapshot)
        .map_err(|refusal| known_user(refusal, &args.user, snapshot))
}

/// # Errors
///
/// [`Refused`] for a bad name or what the page refuses.
pub fn group(args: &GroupArgs, wanted: Toggle, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(|changes| group_onto(args, wanted, snapshot, changes))
}

/// # Errors
///
/// As [`group`].
pub fn group_onto(
    args: &GroupArgs,
    wanted: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let edited = if wanted == Toggle::On {
        add_group(&args.group, changes, snapshot)
    } else {
        remove_group(&args.group, changes, snapshot)
    };

    edited.map_err(|refusal| known_group(refusal, &args.group, snapshot))
}

/// The user's groups after `add` and `remove`, `None` when neither asks
/// for a change.
fn wanted_groups(
    user: &UserName,
    add: &[GroupName],
    remove: &[GroupName],
    snapshot: &Snapshot,
) -> Result<Option<BTreeSet<GroupName>>, Refused> {
    if add.is_empty() && remove.is_empty() {
        return Ok(None);
    }

    let mut wanted = accounts(snapshot).map_err(rule)?.groups_of(user);
    for group in add {
        wanted.insert(group.clone());
    }

    for group in remove {
        wanted.remove(group);
    }

    Ok(Some(wanted))
}

/// The password from standard input's first line, or asked twice on the
/// terminal without echo. A dry run asks nothing, its plan never shows
/// the password.
fn read_password(
    source: PasswordSource,
    confirm: Confirm,
    user: &str,
    prompt: &mut dyn Prompt,
) -> Result<Password, Refused> {
    let text = if source.password_stdin {
        prompt
            .line()
            .ok_or_else(|| Refused::Rule("no password was given".to_owned()))?
    } else if confirm.dry_run {
        "dry-run".to_owned()
    } else {
        let first = prompt
            .secret(&format!("New password for {user}: "))?
            .ok_or_else(|| {
                Refused::Rule(
                    "no terminal to ask the password on, pass --password-stdin".to_owned(),
                )
            })?;

        let again = match prompt.secret("Repeat the password: ") {
            Ok(Some(again)) => again,
            Ok(None) => {
                wipe(first);
                return Err(Refused::Rule(why::password_not_repeated().into_owned()));
            }
            Err(interrupted) => {
                wipe(first);
                return Err(interrupted.into());
            }
        };

        let matches = again == first;
        wipe(again);

        if !matches {
            wipe(first);
            return Err(Refused::Rule("the passwords do not match".to_owned()));
        }

        first
    };

    Password::new(without_line_end(text))
        .map_err(|invalid| Refused::Rule(format!("the password is not usable: {invalid}")))
}

fn full_name(text: &str) -> Result<FullName, Refused> {
    FullName::new(text)
        .map_err(|invalid| Refused::Rule(format!("the full name is not usable: {invalid}")))
}

fn rule(refusal: Refusal) -> Refused {
    Refused::page_rule(why::account(refusal))
}

/// A name that is no account gets the closest known one as a hint.
fn known_user(refusal: Refusal, user: &UserName, snapshot: &Snapshot) -> Refused {
    if !matches!(refusal, Refusal::UnknownUser) {
        return rule(refusal);
    }

    let known = super::names::user_names(snapshot);
    Refused::Unknown(format!("no user is called `{user}`, see `users list`"))
        .hinted(user.as_str(), known.iter().map(String::as_str))
}

/// A name that is no group gets the closest known one as a hint.
fn known_group(refusal: Refusal, group: &GroupName, snapshot: &Snapshot) -> Refused {
    if !matches!(refusal, Refusal::UnknownGroup) {
        return rule(refusal);
    }

    let known = super::names::group_names(snapshot);
    Refused::Unknown(format!("no group is called `{group}`, see `groups list`"))
        .hinted(group.as_str(), known.iter().map(String::as_str))
}

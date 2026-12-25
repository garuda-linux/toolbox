//! The plans come from the same core rules the dialogs use.
//! Passwords go from the terminal or standard input into the plan and nowhere else.

mod home;
mod locks;
mod password;
mod refused;

pub use home::home_note;
use locks::lock_now;
pub use locks::{lock_onto, with_lock_flags};
use password::read_password;
use refused::{known_group, known_user, rule};
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{
    AddUser, EditUser, GroupArgs, GroupsCommand, PasswordArgs, RemoveUser, UsersCommand,
};
use toolbox_cli::confirm::{Prompt, Typed};
use toolbox_core::ChangeSet;
use toolbox_core::domains::RemovedGroups;
use toolbox_core::features::users::account::{AccountEdit, set_account};
use toolbox_core::features::users::now::{
    new_user, password_settable, plan_add_user, plan_set_password,
};
use toolbox_core::features::users::{
    Refusal, accounts, add_group, editable, missing_group, remove_group, remove_user, set_groups,
    view,
};
use toolbox_plan::{
    AccountKind, FullName, GroupName, HomeChange, HomeFiles, HomeFolder, NewHome, NewUserParts,
    Plan, Toggle, UserName,
};
use toolbox_state::Snapshot;

use super::act::run;
use super::change::{Refused, fresh, fresh_queue, why};
use super::notes::Notes;
use super::queue::{LiveReads, Queueable};
use super::terminal::Terminal;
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
        UsersCommand::Edit(args) => {
            let queued = edit(&args, &snapshot);
            let planned = Notes::new(&snapshot, &LiveReads::of(runtime, out)).planned(
                &Queueable::EditUser(&args),
                queued,
                out.settings(),
            );

            run(planned, args.confirm, None, runtime, out)
        }
        UsersCommand::Password(args) => {
            let planned = password(
                &args,
                &snapshot,
                &mut Terminal::listening(out.settings().color, runtime.handle()),
            );

            run(planned, args.confirm, None, runtime, out)
        }
        UsersCommand::Lock(args) => lock_now(&args, Toggle::On, &snapshot, runtime, out),
        UsersCommand::Unlock(args) => lock_now(&args, Toggle::Off, &snapshot, runtime, out),
        UsersCommand::Remove(args) => {
            let typed = args
                .delete_home
                .then(|| Typed::removal(args.user.to_string()));

            let planned = remove(&args, &snapshot);
            run(planned, args.confirm, typed.as_ref(), runtime, out)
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

    if let Some(group) = missing_group(&args.groups, &ChangeSet::default(), snapshot) {
        return Err(known_group(Refusal::UnknownGroup, group, snapshot));
    }

    let shell = args.shell.clone();
    let mut groups = args.groups.iter().cloned().collect::<BTreeSet<_>>();

    if args.admin {
        // The add-user dialog's Administrator switch, which a system
        // without the admin group does not offer.
        let admin = view::admin_group(snapshot, &ChangeSet::default())
            .ok_or_else(|| Refused::Rule(why::no_admin_group().into_owned()))?;

        groups.insert(admin.clone());
    }

    let parts = NewUserParts {
        name,
        full_name,
        shell,
        groups,
        home: NewHome::Standard,
        uid: None,
        kind: AccountKind::Person,
    };

    let user = new_user(parts, snapshot).map_err(rule)?;
    let password = read_password(args.password, args.confirm, args.user.as_str(), prompt)?;

    Ok(plan_add_user(user, Some(password)))
}

/// Full name, login shell and groups, through the queue.
///
/// # Errors
///
/// [`Refused`] for an unknown user, a bad value or what the page refuses.
pub fn edit(args: &EditUser, snapshot: &Snapshot) -> Result<ChangeSet, Refused> {
    fresh_queue(
        || format!("{} has these settings already", args.user),
        |changes| edit_onto(args, snapshot, changes),
    )
}

/// # Errors
///
/// As [`edit`].
pub fn edit_onto(
    args: &EditUser,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    if let Some(both) = args
        .add_groups
        .iter()
        .find(|group| args.remove_groups.contains(group))
    {
        return Err(Refused::Usage(format!(
            "`{both}` is named by both --add-group and --remove-group"
        )));
    }

    let user = &args.user;
    editable(user, accounts(snapshot).map_err(rule)?)
        .map_err(|refusal| known_user(refusal, user, snapshot))?;

    let wanted = wanted_groups(
        user,
        &args.add_groups,
        &args.remove_groups,
        changes,
        snapshot,
    )?;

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
    password_settable(&args.user, snapshot)
        .map_err(|refusal| known_user(refusal, &args.user, snapshot))?;

    let password = read_password(args.password, args.confirm, args.user.as_str(), prompt)?;

    plan_set_password(&args.user, password, snapshot)
        .map_err(|refusal| known_user(refusal, &args.user, snapshot))
}

/// # Errors
///
/// [`Refused`] for an unknown user, root or the user running this.
pub fn remove(args: &RemoveUser, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(
        || format!("{} is gone already", args.user),
        |changes| remove_onto(args, snapshot, changes),
    )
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
    let state = if wanted.is_on() {
        "exists already"
    } else {
        "does not exist"
    };

    fresh(
        || format!("the group {} {state}", args.group),
        |changes| group_onto(args, wanted, snapshot, changes),
    )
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

/// The user's groups after `changes`, `add` and `remove`, `None` when
/// neither of the two asks for a change.
fn wanted_groups(
    user: &UserName,
    add: &[GroupName],
    remove: &[GroupName],
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<Option<BTreeSet<GroupName>>, Refused> {
    if add.is_empty() && remove.is_empty() {
        return Ok(None);
    }

    if let Some(group) = missing_group(add.iter().chain(remove), changes, snapshot) {
        let refusal = if changes.wish::<RemovedGroups>(group).is_some() {
            Refusal::GroupLeaving
        } else {
            Refusal::UnknownGroup
        };

        return Err(known_group(refusal, group, snapshot));
    }

    let accounts = accounts(snapshot).map_err(rule)?;

    if let Some(group) = remove.iter().find(|group| accounts.is_primary(user, group)) {
        return Err(Refused::Rule(format!(
            "`{group}` is the primary group of {user}, and an account always has one"
        )));
    }

    let mut wanted: BTreeSet<GroupName> = view::choices(user, snapshot, changes)
        .into_iter()
        .filter(|choice| choice.member)
        .map(|choice| choice.group)
        .collect();

    for group in add {
        wanted.insert(group.clone());
    }

    for group in remove {
        wanted.remove(group);
    }

    Ok(Some(wanted))
}

fn full_name(text: &str) -> Result<FullName, Refused> {
    FullName::new(text)
        .map_err(|invalid| Refused::Rule(format!("the full name is not usable: {invalid}")))
}

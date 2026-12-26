//! The procedures of the root actions that create, change and remove
//! users and groups. Every name follows a `--`, so none can be read as an
//! option, and the password never is an argument.

#[cfg(test)]
mod tests;

use super::run;
use crate::procedure::{AccountRemoval, Command, Invocation, Program, RootBuiltin, home_folder};
use crate::{
    AccountKind, FullName, GroupMark, GroupName, HomeChange, HomeFiles, HomeFolder, NewHome,
    NewUser, Password, Toggle, UserName, UserRemoval,
};

/// The home folder is always asked for or refused with a flag (`-m`,
/// `-M`), so `CREATE_HOME` of `/etc/login.defs` decides nothing. `-m`
/// makes it from `/etc/skel`. The shell is checked like in `SetShell`:
/// useradd as root takes any program. The user id comes without `-o`, so
/// useradd refuses one that is in use.
pub(super) fn create_user(user: &NewUser) -> Vec<Invocation> {
    let user = user.parts();
    let mut steps = Vec::new();
    let mut command = Command::new(Program::Useradd);

    if user.kind == AccountKind::Service {
        command = command.arg("-r");
    }

    command = match &user.home {
        NewHome::Standard => command.arg("-m"),
        NewHome::At(home) => command.args(["-m", "-d", home.as_str()]),
        NewHome::Absent => command.arg("-M"),
    };

    if let NewHome::At(home) = &user.home {
        steps.push(Invocation::Builtin(RootBuiltin::RequireSafeHome(
            home.clone(),
        )));
    }

    if let Some(uid) = user.uid {
        command = command.args(["-u", &uid.to_string()]);
    }

    if !user.full_name.is_empty() {
        command = command.args(["-c", user.full_name.as_str()]);
    }

    if let Some(shell) = &user.shell {
        steps.push(Invocation::Builtin(RootBuiltin::RequireListedShell(
            shell.clone(),
        )));
        command = command.args(["-s", shell.as_str()]);
    }

    if !user.groups.is_empty() {
        let groups: Vec<&str> = user.groups.iter().map(GroupName::as_str).collect();

        command = command.args(["-G", &groups.join(",")]);
    }

    steps.push(run(command.args(["--", user.name.as_str()])));
    steps
}

/// chpasswd reads `user:password` lines from its standard input and
/// prints nothing on success. A password would open a login to a system
/// account.
pub(super) fn set_password(user: &UserName, password: Option<&Password>) -> Vec<Invocation> {
    vec![
        Invocation::Builtin(RootBuiltin::RequireOrdinaryUser(user.clone())),
        Invocation::Feed {
            command: Command::new(Program::Chpasswd),
            input: password.map(|password| password.chpasswd_input(user)),
        },
    ]
}

pub(super) fn delete_user(user: &UserName, removal: &UserRemoval) -> Vec<Invocation> {
    let command = Command::new(Program::Userdel);
    let command = match removal.home {
        HomeFolder::Keep => command,
        HomeFolder::Delete => command.arg("-r"),
    };

    vec![
        Invocation::Builtin(RootBuiltin::CheckRemoval(AccountRemoval::User {
            user: user.clone(),
            removal: removal.clone(),
        })),
        run(command.args(["--", user.as_str()])),
    ]
}

/// Locking root can shut the last way in, unlocking a system account opens
/// a login nobody meant to have.
pub(super) fn set_locked(user: &UserName, locked: Toggle) -> Vec<Invocation> {
    let flag = if locked.is_on() { "-L" } else { "-U" };

    vec![
        Invocation::Builtin(RootBuiltin::RequireOrdinaryUser(user.clone())),
        run(Command::new(Program::Usermod).args([flag, "--", user.as_str()])),
    ]
}

pub(super) fn set_home_folder(user: &UserName, change: &HomeChange) -> Vec<Invocation> {
    let mut procedure = vec![Invocation::Builtin(RootBuiltin::RequireOrdinaryUser(
        user.clone(),
    ))];

    match change.files {
        HomeFiles::Move => procedure.extend([
            Invocation::Builtin(RootBuiltin::CheckHomeMove(user.clone(), change.clone())),
            Invocation::Builtin(RootBuiltin::RequireFreeHome(
                user.clone(),
                change.home.clone(),
            )),
            Invocation::Builtin(RootBuiltin::MoveHome(user.clone(), change.home.clone())),
        ]),
        HomeFiles::Leave => {
            procedure.push(run(home_folder(user, change.home.as_str(), change.files)));
        }
    }

    procedure
}

/// chfn changes only the name part of the GECOS field. `usermod -c` would
/// replace the whole field and drop room and phone numbers.
pub(super) fn set_full_name(user: &UserName, full_name: &FullName) -> Vec<Invocation> {
    vec![run(Command::new(Program::Chfn).args([
        "-f",
        full_name.as_str(),
        "--",
        user.as_str(),
    ]))]
}

pub(super) fn create_group(group: &GroupName) -> Vec<Invocation> {
    vec![run(
        Command::new(Program::Groupadd).args(["--", group.as_str()])
    )]
}

pub(super) fn delete_group(group: &GroupName, mark: GroupMark) -> Vec<Invocation> {
    vec![
        Invocation::Builtin(RootBuiltin::CheckRemoval(AccountRemoval::Group {
            group: group.clone(),
            mark,
        })),
        run(Command::new(Program::Groupdel).args(["--", group.as_str()])),
    ]
}

/// An admin group gives root through sudo, which no system account may
/// get.
pub(super) fn add_to_group(user: &UserName, group: &GroupName) -> Vec<Invocation> {
    let join = run(gpasswd("-a", user, group));

    if group.is_admin() {
        vec![
            Invocation::Builtin(RootBuiltin::RequireOrdinaryUser(user.clone())),
            join,
        ]
    } else {
        vec![join]
    }
}

pub(super) fn remove_from_group(user: &UserName, group: &GroupName) -> Vec<Invocation> {
    vec![
        Invocation::Builtin(RootBuiltin::CheckRemoval(AccountRemoval::Membership {
            user: user.clone(),
            group: group.clone(),
        })),
        run(gpasswd("-d", user, group)),
    ]
}

fn gpasswd(flag: &str, user: &UserName, group: &GroupName) -> Command {
    Command::new(Program::Gpasswd).args([flag, user.as_str(), "--", group.as_str()])
}

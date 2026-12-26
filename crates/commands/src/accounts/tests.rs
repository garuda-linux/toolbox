mod edits;
mod locks;
mod passwords;

use toolbox_cli::Exit;
use toolbox_cli::args::{
    AddUser, Confirm, EditUser, GroupArgs, PasswordSource, RemoveUser, UserArgs,
};
use toolbox_cli::confirm::Signal;
use toolbox_plan::{GroupName, PlannedAction, RootAction, ShellPath, Toggle, UserName};
use toolbox_state::Snapshot;
use toolbox_state::accounts::{Accounts, CurrentUser};
use toolbox_state::parts::AvailableShells;

use super::locks::lock;
use super::{add, edit, group, remove};
use crate::change::Refused;
use crate::testing::{Reply, Scripted, group_of, terminal, user};

fn snapshot() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(Accounts {
        users: vec![user("hopper", 1001), user("ada", 1000), user("root", 0)],
        groups: vec![
            group_of("hopper", 1001, &[]),
            group_of("audio", 996, &["hopper"]),
            group_of("ada", 1000, &[]),
            group_of("wheel", 998, &["ada"]),
        ],
    });
    snapshot.insert(CurrentUser(UserName::new("ada").unwrap()));
    snapshot.insert(AvailableShells(vec![
        ShellPath::new("/usr/bin/bash").unwrap(),
        ShellPath::new("/usr/bin/fish").unwrap(),
    ]));
    snapshot
}

fn add_args(name: &str) -> AddUser {
    AddUser {
        user: name.parse().unwrap(),
        full_name: Some("Grace Hopper".parse().unwrap()),
        shell: None,
        admin: true,
        groups: Vec::new(),
        password: PasswordSource::default(),
        confirm: Confirm::default(),
    }
}

fn edit_args(user: &str) -> EditUser {
    EditUser {
        user: user.parse().unwrap(),
        full_name: None,
        shell: None,
        add_groups: Vec::new(),
        remove_groups: Vec::new(),
        home: None,
        move_files: false,
        confirm: Confirm::default(),
    }
}

fn user_args(name: &str) -> UserArgs {
    UserArgs {
        user: name.parse().unwrap(),
        confirm: Confirm::default(),
    }
}

#[test]
fn a_new_admin_is_created_in_wheel_with_its_password() {
    let mut prompt = Scripted::new([Reply::Secret("s3cret!\n"), Reply::Secret("s3cret!\n")]);

    let plan = add(&add_args("grace"), &snapshot(), &mut prompt).unwrap();

    let PlannedAction::Root(RootAction::CreateUser { user }) = &plan.steps()[0].action else {
        panic!("the first step creates the account");
    };

    assert!(
        user.parts()
            .groups
            .contains(&GroupName::new("wheel").unwrap())
    );

    assert!(matches!(
        plan.steps()[1].action,
        PlannedAction::Root(RootAction::SetPassword {
            user: _,
            password: _
        })
    ));
}

#[test]
fn two_different_passwords_create_nothing() {
    let mut prompt = Scripted::new([Reply::Secret("one\n"), Reply::Secret("two\n")]);

    let refused = add(&add_args("grace"), &snapshot(), &mut prompt).unwrap_err();

    assert!(refused.message().contains("do not match"));
}

/// A closed second question is no mismatch, so it says so.
#[test]
fn a_closed_second_password_question_says_it_was_not_repeated() {
    let mut prompt = Scripted::new([Reply::Secret("one\n"), Reply::Closed]);

    let refused = add(&add_args("grace"), &snapshot(), &mut prompt).unwrap_err();

    assert!(
        refused.message().contains("was not repeated"),
        "{}",
        refused.message()
    );
}

#[test]
fn a_signal_at_the_password_question_ends_with_its_exit_and_says_nothing() {
    for (signal, exit) in [
        (Signal::Interrupt, Exit::Interrupted),
        (Signal::Terminate, Exit::Terminated),
        (Signal::HangUp, Exit::HungUp),
    ] {
        let mut prompt = Scripted::new([Reply::Stopped(signal)]);
        let refused = add(&add_args("grace"), &snapshot(), &mut prompt).unwrap_err();

        assert_eq!(refused, Refused::Interrupted(signal));
        assert_eq!(refused.exit(), exit);
        assert_eq!(refused.message(), "");
    }
}

#[test]
fn without_a_terminal_the_password_must_come_from_stdin() {
    let mut prompt = Scripted::piped("piped\n");

    add(&add_args("grace"), &snapshot(), &mut prompt).unwrap_err();

    let mut args = add_args("grace");
    args.password.password_stdin = true;
    add(&args, &snapshot(), &mut prompt).unwrap();
}

#[test]
fn a_dry_run_asks_for_no_password() {
    let mut args = add_args("grace");
    args.confirm.dry_run = true;
    let mut prompt = terminal(&[]);

    let plan = add(&args, &snapshot(), &mut prompt).unwrap();
    assert_eq!(plan.steps().len(), 2);
}

#[test]
fn a_taken_name_is_refused_before_any_password_is_asked() {
    let mut prompt = terminal(&[]);

    let refused = add(&add_args("hopper"), &snapshot(), &mut prompt).unwrap_err();
    assert_eq!(refused.exit(), Exit::PageRule);
    assert_eq!(refused.message(), "a user by this name exists already");
}

#[test]
fn an_edit_joins_and_leaves_groups_and_changes_the_shell() {
    let args = EditUser {
        shell: Some("/usr/bin/fish".parse().unwrap()),
        add_groups: vec!["wheel".parse().unwrap()],
        remove_groups: vec!["audio".parse().unwrap()],
        ..edit_args("hopper")
    };

    let plan = edit(&args, &snapshot()).unwrap().plan();
    let text = format!("{:?}", plan.steps());
    assert!(text.contains("wheel"), "joins wheel: {text}");
    assert!(text.contains("audio"), "leaves audio: {text}");
    assert!(text.contains("fish"), "changes the shell: {text}");
}

#[test]
fn an_unlisted_shell_is_refused() {
    let args = EditUser {
        shell: Some("/usr/bin/zsh".parse().unwrap()),
        ..edit_args("hopper")
    };

    edit(&args, &snapshot()).unwrap_err();
}

/// The dialog's rule: one edit, all of it or nothing.
#[test]
fn a_refused_home_folder_takes_the_new_full_name_along() {
    let args = EditUser {
        full_name: Some("Ada L.".parse().unwrap()),
        home: Some("/srv/ada".parse().unwrap()),
        move_files: true,
        ..edit_args("ada")
    };

    let refused = edit(&args, &snapshot()).unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
}

#[test]
fn the_running_user_cannot_lock_or_remove_itself() {
    let locked = lock(&user_args("ada"), Toggle::On, &snapshot()).unwrap_err();
    assert_eq!(locked.exit(), Exit::PageRule);

    let removal = RemoveUser {
        user: "ada".parse().unwrap(),
        delete_home: false,
        confirm: Confirm::default(),
    };

    let removed = remove(&removal, &snapshot()).unwrap_err();
    assert_eq!(removed.exit(), Exit::PageRule);
}

#[test]
fn a_home_folder_elsewhere_is_not_deleted() {
    let mut hopper = user("hopper", 1001);
    hopper.home = Err(toolbox_text::plain("/opt/app"));
    let mut system = snapshot();
    system.insert(Accounts {
        users: vec![hopper],
        groups: Vec::new(),
    });

    let removal = RemoveUser {
        user: "hopper".parse().unwrap(),
        delete_home: true,
        confirm: Confirm::default(),
    };

    let refused = remove(&removal, &system).unwrap_err();
    assert_eq!(refused.exit(), Exit::PageRule);
    assert!(
        refused.message().contains("only a home folder below /home"),
        "{refused:?}"
    );
}

#[test]
fn a_new_group_is_planned() {
    let added = GroupArgs {
        group: "media".parse().unwrap(),
        confirm: Confirm::default(),
    };

    let plan = group(&added, Toggle::On, &snapshot()).unwrap().plan();

    assert_ne!(plan.steps().len(), 0);
}

#[test]
fn an_unknown_account_or_group_hints_at_the_closest_one() {
    let refused = lock(&user_args("hoper"), Toggle::On, &snapshot()).unwrap_err();
    assert_eq!(refused.exit(), Exit::Unavailable);
    assert_eq!(
        refused.message(),
        "no user is called `hoper`, see `users list`\ndid you mean `hopper`?"
    );

    let group_typo = GroupArgs {
        group: "audoi".parse().unwrap(),
        confirm: Confirm::default(),
    };

    let group_refused = group(&group_typo, Toggle::Off, &snapshot()).unwrap_err();
    assert_eq!(group_refused.exit(), Exit::Unavailable);
    assert_eq!(
        group_refused.message(),
        "no group is called `audoi`, see `groups list`\ndid you mean `audio`?"
    );
}

/// The add-user dialog offers no Administrator switch without `wheel`.
#[test]
fn an_admin_without_a_wheel_group_is_refused() {
    let mut system = snapshot();
    let mut accounts = system.part::<Accounts>().unwrap().clone();
    accounts
        .groups
        .retain(|group| group.name.as_str() != "wheel");
    system.insert(accounts);

    let mut prompt = terminal(&[]);

    let refused = add(&add_args("grace"), &system, &mut prompt).unwrap_err();

    assert!(matches!(refused, Refused::Rule(_)), "{refused:?}");
}

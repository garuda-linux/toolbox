mod locks;

use toolbox_cli::Exit;
use toolbox_cli::args::{
    AddUser, Confirm, EditUser, GroupArgs, PasswordSource, RemoveUser, UserArgs,
};
use toolbox_cli::confirm::{Interrupted, Prompt, Signal};
use toolbox_plan::{
    GroupName, HomeDirectory, PlannedAction, RootAction, ShellPath, Toggle, UserName,
};
use toolbox_state::Snapshot;
use toolbox_state::accounts::{Accounts, CurrentUser, Group, User};
use toolbox_state::parts::AvailableShells;

use super::{add, edit, group, lock, remove};
use crate::change::Refused;

/// Answers with fixed lines: the secret questions get `secrets` in turn,
/// standard input gives `stdin`.
struct Answers {
    terminal: bool,
    secrets: Vec<&'static str>,
    stdin: Option<&'static str>,
}

/// A signal at the password question.
struct Stopped(Signal);

impl Prompt for Stopped {
    fn is_terminal(&self) -> bool {
        true
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        None
    }

    fn secret(&mut self, _question: &str) -> Result<Option<String>, Interrupted> {
        Err(Interrupted(self.0))
    }
}

impl Prompt for Answers {
    fn is_terminal(&self) -> bool {
        self.terminal
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        None
    }

    fn secret(&mut self, _question: &str) -> Result<Option<String>, Interrupted> {
        Ok((!self.secrets.is_empty()).then(|| self.secrets.remove(0).to_owned()))
    }

    fn line(&mut self) -> Option<String> {
        self.stdin.map(str::to_owned)
    }
}

fn user(name: &str, uid: u32) -> User {
    User {
        name: UserName::new(name).unwrap(),
        uid,
        gid: uid,
        gecos: toolbox_text::plain(""),
        home: Ok(HomeDirectory::new(format!("/home/{name}")).unwrap()),
        shell: Ok("/usr/bin/bash".parse().unwrap()),
    }
}

fn group_of(name: &str, gid: u32, members: &[&str]) -> Group {
    Group {
        name: GroupName::new(name).unwrap(),
        gid,
        members: members
            .iter()
            .map(|member| UserName::new(*member).unwrap())
            .collect(),
    }
}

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

#[test]
fn a_new_admin_is_created_in_wheel_with_its_password() {
    let mut prompt = Answers {
        terminal: true,
        secrets: vec!["s3cret!\n", "s3cret!\n"],
        stdin: None,
    };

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
    let mut prompt = Answers {
        terminal: true,
        secrets: vec!["one\n", "two\n"],
        stdin: None,
    };

    let refused = add(&add_args("grace"), &snapshot(), &mut prompt).unwrap_err();
    assert!(refused.message().contains("do not match"));
}

/// A closed second question is no mismatch, so it says so.
#[test]
fn a_closed_second_password_question_says_it_was_not_repeated() {
    let mut prompt = Answers {
        terminal: true,
        secrets: vec!["one\n"],
        stdin: None,
    };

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
        let refused = add(&add_args("grace"), &snapshot(), &mut Stopped(signal)).unwrap_err();

        assert_eq!(refused, Refused::Interrupted(signal));
        assert_eq!(refused.exit(), exit);
        assert_eq!(refused.message(), "");
    }
}

#[test]
fn without_a_terminal_the_password_must_come_from_stdin() {
    let mut prompt = Answers {
        terminal: false,
        secrets: Vec::new(),
        stdin: Some("piped\n"),
    };

    add(&add_args("grace"), &snapshot(), &mut prompt).unwrap_err();

    let mut args = add_args("grace");
    args.password.password_stdin = true;
    add(&args, &snapshot(), &mut prompt).unwrap();
}

#[test]
fn a_dry_run_asks_for_no_password() {
    let mut args = add_args("grace");
    args.confirm.dry_run = true;
    let mut prompt = Stopped(Signal::Interrupt);

    let plan = add(&args, &snapshot(), &mut prompt).unwrap();
    assert_eq!(plan.steps().len(), 2);
}

#[test]
fn a_taken_name_is_refused_before_any_password_is_asked() {
    let mut prompt = Answers {
        terminal: true,
        secrets: Vec::new(),
        stdin: None,
    };

    let refused = add(&add_args("hopper"), &snapshot(), &mut prompt).unwrap_err();
    assert_eq!(refused.exit(), Exit::PageRule);
    assert_eq!(refused.message(), "a user by this name exists already");
}

#[test]
fn an_edit_joins_and_leaves_groups_and_changes_the_shell() {
    let args = EditUser {
        user: "hopper".parse().unwrap(),
        full_name: None,
        shell: Some("/usr/bin/fish".parse().unwrap()),
        add_groups: vec!["wheel".parse().unwrap()],
        remove_groups: vec!["audio".parse().unwrap()],
        home: None,
        move_files: false,
        confirm: Confirm::default(),
    };

    let plan = edit(&args, &snapshot()).unwrap();
    let text = format!("{:?}", plan.steps());
    assert!(text.contains("wheel"), "joins wheel: {text}");
    assert!(text.contains("audio"), "leaves audio: {text}");
    assert!(text.contains("fish"), "changes the shell: {text}");
}

#[test]
fn an_unlisted_shell_is_refused() {
    let args = EditUser {
        user: "hopper".parse().unwrap(),
        full_name: None,
        shell: Some("/usr/bin/zsh".parse().unwrap()),
        add_groups: Vec::new(),
        remove_groups: Vec::new(),
        home: None,
        move_files: false,
        confirm: Confirm::default(),
    };

    edit(&args, &snapshot()).unwrap_err();
}

/// The dialog's rule: one edit, all of it or nothing.
#[test]
fn a_refused_home_folder_takes_the_new_full_name_along() {
    let args = EditUser {
        user: "ada".parse().unwrap(),
        full_name: Some("Ada L.".parse().unwrap()),
        shell: None,
        add_groups: Vec::new(),
        remove_groups: Vec::new(),
        home: Some("/srv/ada".parse().unwrap()),
        move_files: true,
        confirm: Confirm::default(),
    };

    let refused = edit(&args, &snapshot()).unwrap_err();
    assert_eq!(refused.exit(), Exit::PageRule);
}

#[test]
fn the_running_user_cannot_lock_or_remove_itself() {
    let me = UserArgs {
        user: "ada".parse().unwrap(),
        confirm: Confirm::default(),
    };

    let locked = lock(&me, Toggle::On, &snapshot()).unwrap_err();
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
fn a_new_group_is_planned() {
    let added = GroupArgs {
        group: "media".parse().unwrap(),
        confirm: Confirm::default(),
    };

    let plan = group(&added, Toggle::On, &snapshot()).unwrap();

    assert_ne!(plan.steps().len(), 0);
}

#[test]
fn an_unknown_account_or_group_hints_at_the_closest_one() {
    let typo = UserArgs {
        user: "hoper".parse().unwrap(),
        confirm: Confirm::default(),
    };

    let refused = lock(&typo, Toggle::On, &snapshot()).unwrap_err();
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

    let mut prompt = Answers {
        terminal: true,
        secrets: vec!["s3cret!\n", "s3cret!\n"],
        stdin: None,
    };

    let refused = add(&add_args("grace"), &system, &mut prompt).unwrap_err();

    assert!(matches!(refused, Refused::Rule(_)), "{refused:?}");
}

/// A refused change under `--json` is one JSON Lines error on standard
/// output, and the exit code is the refusal's.
#[test]
fn a_refused_change_under_json_is_one_error_line() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let me = UserArgs {
        user: "ada".parse().unwrap(),
        confirm: Confirm::default(),
    };

    let planned = lock(&me, Toggle::On, &snapshot());
    let confirm = Confirm {
        yes: true,
        json: true,
        ..Confirm::default()
    };

    let mut out = Vec::new();
    let exit = crate::act::run(
        planned,
        confirm,
        None,
        &runtime,
        &mut crate::out::Out::new(&mut out, crate::out::OutputSettings::default()),
    );

    let text = String::from_utf8(out).unwrap();
    assert_eq!(exit, Exit::PageRule);
    assert!(
        text.starts_with(r#"{"schema":1,"event":"error","message":"#),
        "{text}"
    );
    assert_eq!(text.lines().count(), 1, "{text}");
}

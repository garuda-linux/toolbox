//! Where the password of `users add` and `users password` comes from.

use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, PasswordArgs, PasswordSource};
use toolbox_cli::confirm::{NoLine, Prompt};
use toolbox_state::accounts::Accounts;

use super::super::{add, password};
use super::{Answers, add_args, snapshot, user};

/// Standard input whose first line outgrew the reader's room.
struct Overlong;

impl Prompt for Overlong {
    fn is_terminal(&self) -> bool {
        false
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        None
    }

    fn line(&mut self) -> Result<String, NoLine> {
        Err(NoLine::TooLong)
    }
}

fn no_terminal() -> Answers {
    Answers {
        terminal: false,
        secrets: Vec::new(),
        stdin: None,
    }
}

fn password_args(user: &str) -> PasswordArgs {
    PasswordArgs {
        user: user.parse().unwrap(),
        password: PasswordSource::default(),
        confirm: Confirm::default(),
    }
}

#[test]
fn without_a_terminal_the_question_needs_one_as_a_change_does() {
    let added = add(&add_args("grace"), &snapshot(), &mut no_terminal()).unwrap_err();
    let set = password(&password_args("hopper"), &snapshot(), &mut no_terminal()).unwrap_err();

    for refused in [added, set] {
        assert_eq!(refused.exit(), Exit::NeedsYes);
        assert_eq!(
            refused.message(),
            "no terminal to ask the password on, pass --password-stdin"
        );
    }
}

#[test]
fn an_unknown_account_is_named_before_the_password_is_asked() {
    let refused = password(&password_args("zznope"), &snapshot(), &mut no_terminal()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
    assert!(
        refused.message().starts_with("no user is called `zznope`"),
        "{refused:?}"
    );
}

#[test]
fn a_too_long_stdin_line_names_the_limit() {
    let mut args = password_args("hopper");
    args.password.password_stdin = true;

    let refused = password(&args, &snapshot(), &mut Overlong).unwrap_err();

    assert_eq!(
        refused.message(),
        "the password is not usable: the password is longer than 512 bytes"
    );
}

#[test]
fn a_password_of_only_blanks_is_refused() {
    let mut args = password_args("hopper");
    args.password.password_stdin = true;
    let mut prompt = Answers {
        terminal: false,
        secrets: Vec::new(),
        stdin: Some("   \n"),
    };

    let refused = password(&args, &snapshot(), &mut prompt).unwrap_err();

    assert_eq!(
        refused.message(),
        "the password is not usable: the password is only blanks"
    );
}

#[test]
fn a_system_account_is_refused_before_the_password_is_asked() {
    let mut system = snapshot();
    let mut accounts = system.part::<Accounts>().unwrap().clone();
    accounts.users.push(user("http", 33));
    system.insert(accounts);
    let mut prompt = Answers {
        terminal: true,
        secrets: vec!["s3cret!\n", "s3cret!\n"],
        stdin: None,
    };

    let refused = password(&password_args("http"), &system, &mut prompt).unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert_eq!(prompt.secrets.len(), 2, "no password was asked");
}

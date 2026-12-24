//! What becomes of an account whose home folder did not move, for each
//! point at which usermod can end.

use std::fs;
use std::path::Path;

use toolbox_plan::protocol::{Failure, Outcome};
use toolbox_plan::testing::accounts::PASSWD;
use toolbox_plan::{HomeDirectory, StepId, UserName};

use super::super::home::moved;
use super::FakeRunner;
use crate::test_support::printed;

const OLD: &str = "/home/user.guest";
const NEW: &str = "/srv/new";
const MOVE: &str = "always: usermod -d /srv/new -m -- user";
const BACK: &str = "always: usermod -d /home/user.guest -- user";

fn failed() -> Outcome {
    Outcome::Failed {
        cause: Failure::ExitCode { code: 12 },
        cleanup_failed: Vec::new(),
    }
}

fn move_home(root: &Path, runner: &mut FakeRunner) -> (Outcome, String) {
    let mut events = Vec::new();
    let outcome = moved(
        root,
        StepId::new(1),
        (
            &UserName::new("user").unwrap(),
            &HomeDirectory::new(NEW).unwrap(),
        ),
        runner,
        &mut events,
    );

    (outcome, printed(&events))
}

/// Moves a home with two files, while `during` changes the root as
/// usermod does before it fails. Returns the commands and what was said.
fn move_with(during: impl FnOnce(&Path) + 'static) -> (Vec<String>, String) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();

    fs::create_dir_all(root.join("etc")).unwrap();
    fs::write(root.join("etc/passwd"), PASSWD).unwrap();
    fs::create_dir_all(root.join("home/user.guest/deep")).unwrap();
    fs::create_dir_all(root.join("srv")).unwrap();
    fs::write(root.join("home/user.guest/a"), "a").unwrap();
    fs::write(root.join("home/user.guest/deep/b"), "b").unwrap();

    let mut runner = FakeRunner {
        outcomes: [failed()].into(),
        during: Some(Box::new(move || during(&root))),
        ..FakeRunner::default()
    };

    let (outcome, said) = move_home(dir.path(), &mut runner);

    assert_eq!(outcome, failed());
    (runner.ran, said)
}

/// Edit: the entry of `user` names the new home, as usermod writes it.
fn write_entry(root: &Path) {
    let passwd = PASSWD.replace(OLD, NEW);
    assert_ne!(passwd, PASSWD);
    fs::write(root.join("etc/passwd"), passwd).unwrap();
}

fn copy_first_file(root: &Path) {
    fs::create_dir_all(root.join("srv/new/deep")).unwrap();
    fs::write(root.join("srv/new/a"), "a").unwrap();
}

#[test]
fn a_move_that_never_began_gives_the_old_home_back() {
    let (ran, said) = move_with(write_entry);

    assert_eq!(ran, [MOVE, BACK]);
    assert!(
        said.contains("the home folder /home/user.guest again"),
        "{said}"
    );
    assert!(!said.contains("copy"), "{said}");
}

#[test]
fn a_copy_cut_off_gives_the_old_home_back_and_is_named() {
    let (ran, said) = move_with(|root| {
        write_entry(root);
        copy_first_file(root);
    });

    assert_eq!(ran, [MOVE, BACK]);
    assert!(
        said.contains("The copy in /srv/new may be incomplete and stays"),
        "{said}"
    );
}

#[test]
fn an_old_home_usermod_began_to_delete_is_not_given_back() {
    let (ran, said) = move_with(|root| {
        write_entry(root);
        copy_first_file(root);
        fs::write(root.join("srv/new/deep/b"), "b").unwrap();
        fs::remove_file(root.join("home/user.guest/deep/b")).unwrap();
    });

    assert_eq!(ran, [MOVE]);
    assert!(
        said.contains("user keeps the home folder /srv/new"),
        "{said}"
    );
}

/// For an account that runs programs usermod ends before it writes.
#[test]
fn an_entry_usermod_never_wrote_needs_no_undoing() {
    let (ran, said) = move_with(|_| {});

    assert_eq!(ran, [MOVE]);
    assert_eq!(said, "");
}

#[test]
fn a_stop_before_the_move_keeps_usermod_from_running() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("etc")).unwrap();
    fs::write(dir.path().join("etc/passwd"), PASSWD).unwrap();

    let mut runner = FakeRunner {
        finish_after: Some(0),
        ..FakeRunner::default()
    };

    let (outcome, _) = move_home(dir.path(), &mut runner);

    assert_eq!(outcome, Outcome::Cancelled);
    assert_eq!(runner.ran, Vec::<String>::new());
}

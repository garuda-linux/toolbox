//! A home folder an earlier run moved, or began to move.

use std::fs;
use std::path::Path;

use toolbox_plan::procedure::RootBuiltin;
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{HomeChange, HomeDirectory, HomeFiles};

use super::{etc_with_home, run, user};
use crate::test_support::assert_failed;

const OLD: &str = "/home/user";
const NEW: &str = "/srv/user";

fn again(root: &Path, from: Option<&str>) -> (Outcome, String) {
    let change = HomeChange {
        home: HomeDirectory::new(NEW).unwrap(),
        files: HomeFiles::Move,
        from: from.map(|from| HomeDirectory::new(from).unwrap()),
    };

    run(root, &RootBuiltin::CheckHomeMove(user("user"), change))
}

/// A system whose account names `home` and that has a file in each of
/// `folders`.
fn system(home: &str, folders: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    etc_with_home(dir.path(), home);

    for folder in folders {
        let folder = dir.path().join(folder.trim_start_matches('/'));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("note.txt"), "kept\n").unwrap();
    }

    dir
}

fn assert_kept(root: &Path, folder: &str) {
    let note = root.join(folder.trim_start_matches('/')).join("note.txt");
    assert_eq!(fs::read_to_string(note).unwrap(), "kept\n");
}

#[test]
fn a_move_that_has_not_begun_goes_on() {
    let dir = system(OLD, &[OLD]);

    for from in [Some(OLD), None] {
        assert_eq!(again(dir.path(), from), (Outcome::Succeeded, String::new()));
    }
}

#[test]
fn a_move_that_a_cut_run_finished_is_skipped() {
    let dir = system(NEW, &[NEW]);

    let (outcome, text) = again(dir.path(), Some(OLD));

    assert_eq!(outcome, Outcome::Skipped);
    assert!(text.contains("are in /srv/user already"), "{text}");
    assert!(text.contains("disk that is not mounted"), "{text}");
    assert_kept(dir.path(), NEW);
}

/// The last file of the copy may be cut short, so "what is missing" would
/// leave it and lose the whole one with the old folder.
#[test]
fn a_move_that_stopped_halfway_fails_and_names_both_folders() {
    let dir = system(NEW, &[OLD, NEW]);

    let (outcome, text) = again(dir.path(), Some(OLD));

    assert_failed(outcome);
    assert!(!text.contains("missing"), "{text}");
    for said in [
        "Copy all of it over /srv/user",
        "owners and permissions",
        "replaces files changed in /srv/user since",
        "take the change back",
    ] {
        assert!(text.contains(said), "{said}: {text}");
    }

    assert_kept(dir.path(), OLD);
    assert_kept(dir.path(), NEW);
}

#[test]
fn a_move_that_stopped_behind_the_entry_fails_and_names_both_folders() {
    let dir = system(NEW, &[OLD]);

    let (outcome, text) = again(dir.path(), Some(OLD));

    assert_failed(outcome);
    assert!(text.contains("Rename /home/user to /srv/user"), "{text}");
    assert_kept(dir.path(), OLD);
    assert!(!dir.path().join("srv/user").exists());
}

#[test]
fn files_that_are_nowhere_are_no_finished_move() {
    let gone = system(NEW, &[]);
    let (outcome, text) = again(gone.path(), Some(OLD));
    assert_failed(outcome);
    assert!(text.contains("neither /home/user nor /srv/user"), "{text}");
}

/// A queue saved before the change named the old folder.
#[test]
fn files_of_an_unknown_folder_are_no_finished_move() {
    let there = system(NEW, &[NEW]);

    for from in [None, Some(NEW)] {
        let (outcome, text) = again(there.path(), from);

        assert_failed(outcome);
        assert!(text.contains("not known where the files were"), "{text}");
    }
}

#[test]
fn an_account_that_lives_elsewhere_by_now_keeps_its_files() {
    let dir = system("/srv/other", &[OLD, "/srv/other"]);

    let (outcome, text) = again(dir.path(), Some(OLD));

    assert_failed(outcome);
    assert!(text.contains("is /srv/other by now"), "{text}");
    assert!(text.contains("queue it again"), "{text}");
    assert_kept(dir.path(), "/srv/other");
}

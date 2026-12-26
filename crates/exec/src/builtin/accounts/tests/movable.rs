//! What usermod would only notice after it wrote the new home.

use std::fs;
use std::path::Path;

use toolbox_plan::HomeDirectory;
use toolbox_plan::procedure::RootBuiltin;
use toolbox_plan::protocol::Outcome;

use super::super::movable::used;
use super::{etc_with_home, run, user};
use crate::test_support::assert_failed;

fn free(root: &Path, home: &str) -> (Outcome, String) {
    let home = HomeDirectory::new(home).unwrap();
    run(root, &RootBuiltin::RequireFreeHome(user("user"), home))
}

#[test]
fn a_home_never_moves_below_a_folder_that_does_not_exist() {
    let dir = tempfile::tempdir().unwrap();
    etc_with_home(dir.path(), "/home/user");
    fs::create_dir_all(dir.path().join("home/user")).unwrap();

    let (outcome, text) = free(dir.path(), "/home/missing/deep/user");

    assert_failed(outcome);
    assert!(
        text.contains("the folder /home/missing/deep does not exist"),
        "{text}"
    );
}

#[test]
fn a_home_that_is_gone_has_no_files_to_move() {
    for old in ["/home/user", "/home/file", ""] {
        let dir = tempfile::tempdir().unwrap();
        etc_with_home(dir.path(), old);
        fs::create_dir_all(dir.path().join("home")).unwrap();
        fs::write(dir.path().join("home/file"), "").unwrap();

        let (outcome, text) = free(dir.path(), "/home/fresh");

        assert_failed(outcome);
        assert!(text.contains("there are no files to move"), "{old}: {text}");
    }
}

#[test]
fn a_linked_file_counts_once_and_the_holes_of_a_sparse_one_do_not() {
    let home = tempfile::tempdir().unwrap();
    let deep = home.path().join("deep");
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("note"), [7; 5000]).unwrap();
    fs::hard_link(deep.join("note"), home.path().join("again")).unwrap();
    let sparse = fs::File::create(home.path().join("sparse")).unwrap();
    sparse.set_len(1 << 30).unwrap();

    // Without its blocks on the disk a file counts as empty on btrfs.
    fs::File::open(deep.join("note"))
        .unwrap()
        .sync_all()
        .unwrap();

    assert_eq!(used(home.path()).unwrap(), 5000);
}

use std::fs;
use std::io::ErrorKind;

use rustix::fs::Mode;

use super::open;
use crate::{Backup, Permissions, Replace, replace_at, temp_name};

/// The longest name a Linux file system takes.
const LONGEST: usize = 255;

/// Each would walk to another folder or name the folder itself.
const NO_PLAIN_NAMES: [&str; 4] = ["", ".", "..", "sub/list"];

#[test]
fn two_temporary_names_for_one_file_differ() {
    assert_ne!(temp_name(), temp_name());
    assert!(temp_name().starts_with(".tmp-"));
}

#[test]
fn a_file_with_the_longest_name_is_replaced_and_backed_up() {
    let root = tempfile::tempdir().unwrap();
    let name = "n".repeat(LONGEST);
    let backup = "b".repeat(LONGEST);

    fs::write(root.path().join(&name), "old").unwrap();

    let how = Replace::new(Permissions::Exactly(Mode::from_raw_mode(0o644))).with_backup(&backup);
    let replaced = replace_at(open(root.path()), &name, b"new", &how).unwrap();

    assert_eq!(replaced.synced().unwrap(), Backup::Kept);
    assert_eq!(fs::read_to_string(root.path().join(&name)).unwrap(), "new");
    assert_eq!(
        fs::read_to_string(root.path().join(&backup)).unwrap(),
        "old"
    );
}

fn refused(name: &str, backup: &str) {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("sub")).unwrap();
    fs::write(root.path().join("sub/list"), "old").unwrap();
    fs::write(root.path().join("list"), "old").unwrap();

    let how = Replace::new(Permissions::Exactly(Mode::from_raw_mode(0o644))).with_backup(backup);
    let error = replace_at(open(root.path()), name, b"new", &how).unwrap_err();

    assert_eq!(error.kind(), ErrorKind::InvalidInput, "{name:?} {backup:?}");
    assert_eq!(super::names(root.path()), ["list", "sub"]);
    assert_eq!(super::names(&root.path().join("sub")), ["list"]);
    assert_eq!(
        fs::read_to_string(root.path().join("sub/list")).unwrap(),
        "old"
    );
}

#[test]
fn a_name_that_is_no_plain_name_is_refused() {
    for name in NO_PLAIN_NAMES {
        refused(name, "list.bak");
    }
}

#[test]
fn a_backup_name_that_is_no_plain_name_is_refused() {
    for backup in NO_PLAIN_NAMES {
        refused("list", backup);
    }
}

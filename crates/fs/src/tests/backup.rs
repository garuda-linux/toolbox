use std::fs;

use rustix::fs::Mode;

use super::{names, open};
use crate::{Backup, Permissions, Replace, replace_at};

/// A run cut off between the link of the backup and the last rename leaves
/// both names on one file.
#[test]
fn a_replace_after_a_cut_off_one_leaves_no_temporary_file() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("list");
    let backup = root.path().join("list.bak");
    fs::write(&target, "old").unwrap();
    fs::hard_link(&target, &backup).unwrap();

    let how =
        Replace::new(Permissions::Exactly(Mode::from_raw_mode(0o644))).with_backup("list.bak");

    let kept = replace_at(open(root.path()), "list", b"new", &how)
        .unwrap()
        .synced()
        .unwrap();

    assert_eq!(kept, Backup::Kept);
    assert_eq!(fs::read_to_string(&target).unwrap(), "new");
    assert_eq!(fs::read_to_string(&backup).unwrap(), "old");
    assert_eq!(names(root.path()), ["list", "list.bak"]);
}

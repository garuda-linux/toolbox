use std::fs;
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::{Mode, OFlags};

use super::{SaveError, remove_unread, replace_esp_file, replace_unread};

/// A descriptor of `O_PATH` takes a rename and an unlink and refuses the
/// sync, as an I/O error on the folder does.
fn unsyncable(folder: &Path) -> OwnedFd {
    rustix::fs::open(folder, OFlags::DIRECTORY | OFlags::PATH, Mode::empty()).unwrap()
}

#[test]
fn a_change_whose_folder_cannot_be_synced_is_told_from_a_failed_one() {
    let root = tempfile::tempdir().unwrap();
    let dir = unsyncable(root.path());

    let written = replace_unread(&dir, "list", b"new", None);
    let text = fs::read_to_string(root.path().join("list")).unwrap();
    let removed = remove_unread(&dir, &["list"]);

    assert!(
        matches!(written, Err(SaveError::Unsynced(_))),
        "{written:?}"
    );
    assert_eq!(text, "new");
    assert!(
        matches!(removed, Err(SaveError::Unsynced(_))),
        "{removed:?}"
    );
    assert!(!root.path().join("list").exists());
}

#[test]
fn a_backup_that_cannot_be_synced_leaves_the_esp_file_alone() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("loader.conf"), "old").unwrap();
    let dir = unsyncable(root.path());

    let written = replace_esp_file(
        &dir,
        "loader.conf",
        b"new",
        Some(("loader.conf.bak", b"old")),
    );

    assert!(
        matches!(written, Err(SaveError::NotWritten(_))),
        "{written:?}"
    );
    assert_eq!(
        fs::read_to_string(root.path().join("loader.conf")).unwrap(),
        "old"
    );
}

#[test]
fn every_name_is_removed_before_the_one_sync() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("old"), "").unwrap();
    fs::write(root.path().join("new"), "").unwrap();

    let removed = remove_unread(&unsyncable(root.path()), &["old", "new"]);

    assert!(
        matches!(removed, Err(SaveError::Unsynced(_))),
        "{removed:?}"
    );
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

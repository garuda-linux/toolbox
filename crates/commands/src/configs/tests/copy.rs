use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use tempfile::TempDir;
use toolbox_cli::Exit;
use toolbox_fs::testing::as_person;
use toolbox_plan::ConfigText;
use toolbox_system::EditFolder;

use super::super::copy::Removed;
use super::super::keep_unsaved;
use crate::testing::under_json;

fn copied(folder: &EditFolder) -> Removed<'_> {
    let text = ConfigText::new("127.0.0.1 localhost\n").unwrap();
    Removed::new(folder, folder.create("hosts", &text).unwrap())
}

#[test]
fn the_copy_goes_when_the_edit_ends() {
    let base = TempDir::new().unwrap();
    let folder = EditFolder::new(base.path());
    let removed = copied(&folder);
    let path = removed.copy().as_str().to_owned();

    drop(removed);

    assert!(!Path::new(&path).exists());
}

/// A write that failed, as for a file that changed on disk meanwhile,
/// loses no edit.
#[test]
fn a_kept_copy_stays_where_it_is_named() {
    let base = TempDir::new().unwrap();
    let folder = EditFolder::new(base.path());
    let mut removed = copied(&folder);
    let path = removed.copy().as_str().to_owned();

    assert_eq!(removed.keep(), "until you log out");
    drop(removed);

    assert!(Path::new(&path).exists(), "{path}");
}

#[test]
fn a_copy_that_cannot_be_marked_is_not_promised_until_the_logout() {
    let base = TempDir::new().unwrap();
    let folder = EditFolder::new(base.path());
    let mut removed = copied(&folder);
    let path = removed.copy().as_str().to_owned();
    fs::create_dir_all(Path::new(&path).with_file_name(".kept")).unwrap();

    assert_eq!(
        removed.keep(),
        "until the next edit or start of the window removes it"
    );
    drop(removed);

    assert!(Path::new(&path).exists(), "{path}");
}

/// An editor, or a program it ran, took every right off the folder. The
/// edit is still in it.
#[test]
fn a_copy_in_a_closed_folder_is_there_and_can_be_kept() {
    as_person(|| {
        let base = TempDir::new().unwrap();
        let folder = EditFolder::new(base.path());
        let mut removed = copied(&folder);
        let path = Path::new(removed.copy().as_str()).to_path_buf();
        let own = path.parent().unwrap();
        fs::set_permissions(own, fs::Permissions::from_mode(0o000)).unwrap();

        assert!(removed.may_exist());
        assert_eq!(removed.keep(), "until you log out");
        drop(removed);

        assert!(path.exists(), "{}", path.display());
    });
}

#[test]
fn a_copy_the_editor_removed_is_not_there() {
    let base = TempDir::new().unwrap();
    let folder = EditFolder::new(base.path());
    let removed = copied(&folder);

    fs::remove_file(removed.copy().as_str()).unwrap();

    assert!(!removed.may_exist());
}

/// A wrong password or a closed dialog is no wish to drop the edit.
#[test]
fn only_a_save_a_no_or_a_stop_removes_the_copy() {
    let base = TempDir::new().unwrap();
    let folder = EditFolder::new(base.path());

    for (exit, stays) in [
        (Exit::Failure, true),
        (Exit::Refused, true),
        (Exit::Success, false),
        (Exit::Declined, false),
        (Exit::Interrupted, false),
    ] {
        let mut removed = copied(&folder);
        let path = removed.copy().as_str().to_owned();

        under_json(|out| keep_unsaved(exit, &mut removed, out));
        drop(removed);

        assert_eq!(Path::new(&path).exists(), stays, "{exit:?}");
    }
}

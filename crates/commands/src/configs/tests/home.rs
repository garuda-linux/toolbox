use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};

use toolbox_cli::Exit;
use toolbox_fs::testing::as_person;

use super::super::unread::writable_home;

/// A link in the home to a file in a folder the user cannot write, such
/// as `/etc/hostname`, is refused before the editor opens.
#[test]
fn a_link_to_a_file_the_user_cannot_write_is_refused_before_the_edit() {
    let home = tempfile::tempdir().unwrap();
    let locked = home.path().join("locked");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("hostname"), "garuda\n").unwrap();
    symlink(locked.join("hostname"), home.path().join(".hostname")).unwrap();
    fs::set_permissions(home.path(), fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();

    let refused = as_person(|| writable_home(&home.path().join(".hostname")));
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    let refused = refused.unwrap_err();
    assert_eq!(refused.exit, Exit::PageRule);
    assert!(
        refused
            .what
            .contains(&locked.join("hostname").display().to_string()),
        "{refused:?}"
    );
    assert!(refused.what.contains("cannot write"), "{refused:?}");
}

#[test]
fn a_link_to_a_file_of_the_user_is_edited() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("kwinrc"), "[Plugins]\n").unwrap();
    symlink(home.path().join("kwinrc"), home.path().join(".kwinrc")).unwrap();

    assert_eq!(writable_home(&home.path().join(".kwinrc")), Ok(()));
}

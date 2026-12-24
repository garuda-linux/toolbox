use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use toolbox_fs::testing::{as_person, make_fifo};
use toolbox_plan::{ConfigText, EditCopy, InvalidConfigTextError, MAX_CONFIG_BYTES};

use super::{EditFolder, EditFolderError};

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o7777
}

fn text(text: &str) -> ConfigText {
    ConfigText::new(text).unwrap()
}

/// Copies in `folder`, by their own folders.
fn copies(folder: &EditFolder) -> usize {
    fs::read_dir(folder.path().unwrap()).unwrap().count()
}

/// The copy as a process that ended left it.
fn orphaned(folder: &EditFolder, copy: &EditCopy) -> PathBuf {
    let own = Path::new(copy.as_str()).parent().unwrap();
    let gone = folder.path().unwrap().join(format!("{}-a", u32::MAX));

    fs::rename(own, &gone).unwrap();
    gone
}

#[test]
fn a_copy_is_private_and_goes_with_its_folder() {
    let base = tempfile::tempdir().unwrap();
    let folder = EditFolder::new(base.path());
    let copy = folder.create("fstab", &text("a = 1\n")).unwrap();
    let path = Path::new(copy.as_str());
    let own = path.parent().unwrap();

    assert_eq!(copy.file_name(), "fstab");
    assert_eq!(own.parent(), folder.path());
    assert_eq!(mode(folder.path().unwrap()), 0o700);
    assert_eq!(mode(own), 0o700);
    assert_eq!(mode(path), 0o600);
    assert_eq!(folder.read(&copy).unwrap().unwrap(), text("a = 1\n"));

    // An editor's own backup beside the copy.
    fs::write(own.join("fstab~"), "a = 1\n").unwrap();
    folder.remove(&copy).unwrap();
    folder.remove(&copy).unwrap();
    assert_eq!(copies(&folder), 0);
}

#[test]
fn two_edits_of_a_file_never_share_a_path() {
    let base = tempfile::tempdir().unwrap();
    let folder = EditFolder::new(base.path());
    let first = folder.create("fstab", &text("a\n")).unwrap();
    folder.remove(&first).unwrap();
    let second = folder.create("fstab", &text("a\n")).unwrap();

    assert_ne!(first, second);
}

/// The window and `configs edit` may each have an edit open.
#[test]
fn a_new_edit_leaves_a_running_one_and_removes_what_a_crash_left() {
    let base = tempfile::tempdir().unwrap();
    let folder = EditFolder::new(base.path());
    let crashed = folder.create("sudoers", &text("secret\n")).unwrap();
    let crashed = orphaned(&folder, &crashed);
    let stray = folder.path().unwrap().join("fstab");
    fs::write(&stray, "of an older version\n").unwrap();

    let running = folder.create("fstab", &text("a\n")).unwrap();
    folder.create("grub", &text("b\n")).unwrap();

    assert!(Path::new(running.as_str()).exists());
    assert!(!crashed.exists());
    assert!(!stray.exists());

    folder.clear_at_end().unwrap();
    assert_eq!(copies(&folder), 0);
}

#[test]
fn a_kept_copy_outlives_its_process_until_the_next_boot() {
    let base = tempfile::tempdir().unwrap();
    let folder = EditFolder::new(base.path());
    let copy = folder.create("fstab", &text("a\n")).unwrap();
    folder.keep(&copy).unwrap();
    let own = orphaned(&folder, &copy);

    folder.clear().unwrap();
    folder.clear_at_end().unwrap();
    assert!(own.join("fstab").exists());
    assert_eq!(mode(&own.join(super::KEPT_MARK)), 0o600);

    fs::write(own.join(super::KEPT_MARK), "another boot\n").unwrap();
    folder.clear().unwrap();
    assert!(!own.exists());
}

#[test]
fn a_wide_open_edit_folder_is_made_private_again() {
    let base = tempfile::tempdir().unwrap();
    let folder = EditFolder::new(base.path());

    fs::create_dir_all(folder.path().unwrap()).unwrap();
    fs::set_permissions(folder.path().unwrap(), fs::Permissions::from_mode(0o777)).unwrap();
    folder
        .create("fstab", &ConfigText::new("a\n").unwrap())
        .unwrap();

    assert_eq!(mode(folder.path().unwrap()), 0o700);
}

#[test]
fn a_linked_edit_folder_is_refused() {
    let base = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let folder = EditFolder::new(base.path());

    fs::create_dir_all(base.path().join("garuda-toolbox")).unwrap();
    symlink(elsewhere.path(), folder.path().unwrap()).unwrap();

    let refused = folder
        .create("sudoers", &ConfigText::new("secret\n").unwrap())
        .unwrap_err();

    let dir = folder.path().unwrap().display();
    assert_eq!(
        refused.to_string(),
        format!("the edit folder {dir} is a link")
    );
    assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 0);
}

#[test]
fn what_the_editor_left_is_read_back_or_refused() {
    let base = tempfile::tempdir().unwrap();
    let folder = EditFolder::new(base.path());
    let copy = folder
        .create("fstab", &ConfigText::new("a\n").unwrap())
        .unwrap();

    folder.stand_in_edit(&copy).unwrap();

    let edited = folder.read(&copy).unwrap().unwrap();

    assert!(edited.as_str().starts_with("a\n# Edited by the dry run"));
    assert!(edited.as_str().ends_with('\n'));

    fs::write(copy.as_str(), [b'a', 0, b'b']).unwrap();
    folder.read(&copy).unwrap().unwrap_err();

    fs::remove_file(copy.as_str()).unwrap();
    folder.read(&copy).unwrap_err();
}

#[test]
fn a_copy_grown_past_the_limit_reads_as_too_large() {
    let base = tempfile::tempdir().unwrap();
    let folder = EditFolder::new(base.path());
    let copy = folder
        .create("fstab", &ConfigText::new("a\n").unwrap())
        .unwrap();

    fs::write(copy.as_str(), vec![b'a'; MAX_CONFIG_BYTES + 1]).unwrap();

    assert_eq!(
        folder.read(&copy).unwrap(),
        Err(InvalidConfigTextError::TooLarge {
            max: MAX_CONFIG_BYTES
        })
    );
}

#[test]
fn a_copy_of_another_folder_is_not_touched() {
    let base = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let foreign = EditFolder::new(other.path())
        .create("fstab", &ConfigText::new("theirs\n").unwrap())
        .unwrap();

    let folder = EditFolder::new(base.path());

    assert!(matches!(
        folder.read(&foreign),
        Err(EditFolderError::Outside)
    ));
    assert!(matches!(
        folder.remove(&foreign),
        Err(EditFolderError::Outside)
    ));
    assert!(matches!(
        folder.stand_in_edit(&foreign),
        Err(EditFolderError::Outside)
    ));
    assert_eq!(fs::read_to_string(foreign.as_str()).unwrap(), "theirs\n");
}

#[test]
fn the_edit_folder_prefers_the_runtime_folder() {
    let runtime = tempfile::tempdir().unwrap();
    let cache = Path::new("/home/user/.cache/garuda-toolbox");
    let with = |value: Option<&str>| {
        let value = value.map(std::ffi::OsString::from);

        EditFolder::from_env(
            |key| {
                assert_eq!(key, "XDG_RUNTIME_DIR");
                value.clone()
            },
            Some(cache),
        )
    };

    assert_eq!(
        with(runtime.path().to_str()).path(),
        Some(runtime.path().join("garuda-toolbox/edit").as_path())
    );

    for unusable in [None, Some("relative/run"), Some("/no/such/runtime/folder")] {
        assert_eq!(
            with(unusable).path(),
            Some(cache.join("edit").as_path()),
            "{unusable:?}"
        );
    }

    EditCopy::new(format!(
        "{}/7-a/fstab",
        with(None).path().unwrap().display()
    ))
    .unwrap();
}

#[test]
fn without_a_runtime_folder_and_a_home_no_copy_is_made() {
    let folder = EditFolder::from_env(|_| None, None);
    let text = ConfigText::new("ours\n").unwrap();

    assert_eq!(folder.path(), None);
    assert!(matches!(
        folder.create("fstab", &text),
        Err(EditFolderError::NoFolder)
    ));
    folder.clear().unwrap();
}

/// Opening it would block until a writer came.
#[test]
fn a_copy_the_editor_left_as_a_pipe_is_refused() {
    let base = tempfile::tempdir().unwrap();
    let folder = EditFolder::new(base.path());
    let copy = folder.create("fstab", &text("a\n")).unwrap();
    fs::remove_file(copy.as_str()).unwrap();
    make_fifo(Path::new(copy.as_str()));

    assert_eq!(
        folder.read(&copy).unwrap_err().to_string(),
        "it is no regular file"
    );
}

fn close(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// An editor may take the rights off its folder, or off one inside it.
#[test]
fn a_leftover_that_cannot_be_removed_stops_no_new_edit() {
    as_person(|| {
        for (closed, mode) in [("", 0o000), ("", 0o500), ("inside", 0o000)] {
            let base = tempfile::tempdir().unwrap();
            let folder = EditFolder::new(base.path());
            let stuck = folder.create("sudoers", &text("secret\n")).unwrap();
            let stuck = orphaned(&folder, &stuck);
            fs::create_dir_all(stuck.join("inside")).unwrap();
            fs::write(stuck.join("inside/file"), "").unwrap();
            close(&stuck.join(closed), mode);

            let removable = folder.path().unwrap().join(format!("{}-b", u32::MAX));
            fs::create_dir_all(&removable).unwrap();
            let stray = folder.path().unwrap().join("fstab");
            fs::write(&stray, "of an older version\n").unwrap();

            let copy = folder.create("fstab", &text("a\n"));

            assert!(copy.is_ok(), "{closed:?} {mode:o}: {copy:?}");
            assert!(!removable.exists());
            assert!(!stray.exists());

            folder.clear().unwrap();
            folder.clear_at_end().unwrap();
            assert!(!Path::new(copy.unwrap().as_str()).exists());
            assert!(stuck.exists());

            close(&stuck, 0o700);
            close(&stuck.join("inside"), 0o700);
        }
    });
}

#[test]
fn a_copy_whose_mark_cannot_be_read_stays() {
    as_person(|| {
        let base = tempfile::tempdir().unwrap();
        let folder = EditFolder::new(base.path());
        let copy = folder.create("fstab", &text("a\n")).unwrap();
        folder.keep(&copy).unwrap();
        let own = orphaned(&folder, &copy);
        let mark = own.join(super::KEPT_MARK);

        close(&mark, 0o000);
        folder.create("grub", &text("b\n")).unwrap();
        assert!(own.join("fstab").exists());

        // Reading a pipe would wait for a writer.
        fs::remove_file(&mark).unwrap();
        make_fifo(&mark);
        folder.create("grub", &text("b\n")).unwrap();
        assert!(own.join("fstab").exists());
    });
}

#[test]
fn an_unusable_edit_folder_is_an_error_that_names_it() {
    as_person(|| {
        let base = tempfile::tempdir().unwrap();
        let folder = EditFolder::new(base.path());
        let dir = folder.path().unwrap().display().to_string();
        let refused = || {
            folder
                .create("fstab", &text("a\n"))
                .unwrap_err()
                .to_string()
        };

        close(base.path(), 0o500);
        let closed = refused();
        close(base.path(), 0o700);
        assert_eq!(
            closed,
            format!("the edit folder {dir} cannot be used: Permission denied (os error 13)")
        );

        fs::create_dir_all(base.path().join("garuda-toolbox")).unwrap();
        fs::write(folder.path().unwrap(), "").unwrap();
        let file = refused();
        assert!(file.contains(&dir), "{file}");
    });
}

mod sudoers;

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;

use tempfile::TempDir;
use toolbox_plan::procedure::Command;
use toolbox_plan::protocol::Outcome;
use toolbox_plan::testing::merge::{PACMAN_FILES, SUDO_FILES};
use toolbox_plan::{
    ConfigText, Fingerprint, MergeChoice, MergeCopy, MergeResolve, Resolution, StepId,
};

use super::{MergeError, Resolved, execute, is_backup, is_fetchable, report, resolve, snapshot};
use crate::config_file::WriteError;
use crate::test_support::{BACKUPS, assert_failed, path, printed, text};

const CURRENT: &str = "#Color\nParallelDownloads = 5\n";
const NEW: &str = "Color\nParallelDownloads = 5\n";

/// What the user picked, before it is tied to the file in use they saw.
#[derive(Clone, Debug)]
enum Picked {
    Keep,
    Take,
    Merged(ConfigText),
}

/// A root with pacman's and sudo's `files` lists as the Lima VM has
/// them, `/etc/pacman.conf` (mode 0640) and its `.pacnew`.
fn system() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    let local = root.path().join("var/lib/pacman/local");

    for (package, files) in [
        ("pacman-7.1.0.r9.g54d9411-4", PACMAN_FILES),
        ("sudo-1.9.17.p2-7", SUDO_FILES),
    ] {
        fs::create_dir_all(local.join(package)).unwrap();
        fs::write(local.join(package).join("files"), files).unwrap();
    }

    fs::write(local.join("ALPM_DB_VERSION"), "9\n").unwrap();
    fs::create_dir_all(root.path().join("etc")).unwrap();
    fs::write(root.path().join("etc/pacman.conf"), CURRENT).unwrap();
    fs::set_permissions(
        root.path().join("etc/pacman.conf"),
        fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    fs::write(root.path().join("etc/pacman.conf.pacnew"), NEW).unwrap();
    root
}

fn merge(copy: &str, resolution: Picked, current: Option<&str>) -> MergeResolve {
    merge_of(copy, NEW, resolution, current)
}

/// The resolve of `copy` as the user saw it holding `copied`.
fn merge_of(copy: &str, copied: &str, resolution: Picked, current: Option<&str>) -> MergeResolve {
    let current = current.map(|content| Fingerprint::of(content.as_bytes()));
    let resolution = match resolution {
        Picked::Keep => Resolution::KeepCurrent { current },
        Picked::Take => Resolution::TakeCopy { current },
        Picked::Merged(text) => Resolution::Merged {
            text,
            current: current.unwrap(),
        },
    };

    MergeResolve::new(
        MergeCopy::new(copy).unwrap(),
        MergeChoice {
            resolution,
            copy: Fingerprint::of(copied.as_bytes()),
        },
    )
    .unwrap()
}

fn pacnew(resolution: Picked) -> MergeResolve {
    merge("/etc/pacman.conf.pacnew", resolution, Some(CURRENT))
}

fn no_check(command: &Command, _text: &ConfigText) -> Outcome {
    panic!("{command} ran for a file that needs no check")
}

fn unchecked(root: &Path, merge: &MergeResolve) -> Result<Resolved, MergeError> {
    resolve(root, merge, no_check)
}

fn executed(root: &Path, merge: &MergeResolve) -> (Outcome, String) {
    let mut events = Vec::new();
    let outcome = execute(
        root,
        StepId::new(1),
        merge,
        &mut events,
        |command, text, _| no_check(command, text),
    );

    (outcome, printed(&events))
}

fn read(root: &TempDir, file: &str) -> Option<String> {
    fs::read_to_string(root.path().join(file)).ok()
}

#[test]
fn a_file_is_a_backup_only_when_a_package_lists_it_so() {
    let root = system();

    assert!(is_backup(root.path(), &path("/etc/pacman.conf")).unwrap());
    assert!(is_backup(root.path(), &path("/etc/sudoers")).unwrap());
    assert!(!is_backup(root.path(), &path("/etc/pacman.d/mirrorlist")).unwrap());
}

#[test]
fn keeping_the_current_file_removes_the_copy_only() {
    let root = system();

    assert_eq!(
        unchecked(root.path(), &pacnew(Picked::Keep)).unwrap(),
        Resolved::Removed
    );
    assert_eq!(read(&root, "etc/pacman.conf").as_deref(), Some(CURRENT));
    assert_eq!(read(&root, "etc/pacman.conf.pacnew"), None);
}

#[test]
fn taking_the_copy_keeps_the_mode_and_backs_the_old_file_up() {
    let root = system();
    let mode = |file: &str| {
        fs::metadata(root.path().join(file))
            .unwrap()
            .permissions()
            .mode()
            & 0o7777
    };

    assert_eq!(
        unchecked(root.path(), &pacnew(Picked::Take)).unwrap(),
        Resolved::Written
    );
    assert_eq!(read(&root, "etc/pacman.conf").as_deref(), Some(NEW));
    assert_eq!(read(&root, "etc/pacman.conf.pacnew"), None);
    assert_eq!(
        read(&root, &format!("{BACKUPS}/etc/pacman.conf")).as_deref(),
        Some(CURRENT)
    );
    assert_eq!(mode("etc/pacman.conf"), 0o640);
}

#[test]
fn a_merged_text_takes_the_files_place() {
    let root = system();
    let merged = "Color\nParallelDownloads = 10\n";
    let resolved = unchecked(root.path(), &pacnew(Picked::Merged(text(merged))));

    assert_eq!(resolved.unwrap(), Resolved::Written);
    assert_eq!(read(&root, "etc/pacman.conf").as_deref(), Some(merged));
    assert_eq!(read(&root, "etc/pacman.conf.pacnew"), None);
}

#[test]
fn a_copy_that_equals_its_file_is_only_removed() {
    let root = system();
    fs::write(root.path().join("etc/pacman.conf.pacnew"), CURRENT).unwrap();
    let same = merge_of(
        "/etc/pacman.conf.pacnew",
        CURRENT,
        Picked::Take,
        Some(CURRENT),
    );

    let (outcome, printed) = executed(root.path(), &same);

    assert_eq!(outcome, Outcome::Succeeded);
    assert_eq!(printed, "removed /etc/pacman.conf.pacnew\r\n");
    assert_eq!(read(&root, "etc/pacman.conf").as_deref(), Some(CURRENT));
    assert_eq!(read(&root, "etc/pacman.conf.pacnew"), None);
    assert_eq!(read(&root, &format!("{BACKUPS}/etc/pacman.conf")), None);
}

#[test]
fn a_copy_without_its_file_moves_into_its_place() {
    let root = system();
    fs::remove_file(root.path().join("etc/pacman.conf")).unwrap();

    let resolved = unchecked(
        root.path(),
        &merge("/etc/pacman.conf.pacnew", Picked::Take, None),
    );

    assert_eq!(resolved.unwrap(), Resolved::Moved);
    assert_eq!(read(&root, "etc/pacman.conf").as_deref(), Some(NEW));
}

#[test]
fn a_file_that_changed_since_the_comparison_stays() {
    let root = system();
    fs::write(root.path().join("etc/pacman.conf"), "edited meanwhile\n").unwrap();

    let resolved = unchecked(root.path(), &pacnew(Picked::Take));

    assert!(matches!(
        resolved,
        Err(MergeError::Write(WriteError::Changed))
    ));
    assert_eq!(read(&root, "etc/pacman.conf.pacnew").as_deref(), Some(NEW));
}

#[test]
fn a_copy_of_a_file_no_package_backs_up_is_refused() {
    let root = system();
    fs::create_dir_all(root.path().join("etc/pacman.d")).unwrap();
    fs::write(root.path().join("etc/pacman.d/mirrorlist.pacnew"), NEW).unwrap();

    let resolved = unchecked(
        root.path(),
        &merge("/etc/pacman.d/mirrorlist.pacnew", Picked::Keep, None),
    );

    assert!(matches!(resolved, Err(MergeError::NoBackup)));
    assert!(root.path().join("etc/pacman.d/mirrorlist.pacnew").exists());
}

#[test]
fn a_copy_that_is_a_symlink_is_refused() {
    let root = system();
    fs::remove_file(root.path().join("etc/pacman.conf.pacnew")).unwrap();
    fs::write(root.path().join("etc/elsewhere"), NEW).unwrap();
    symlink("elsewhere", root.path().join("etc/pacman.conf.pacnew")).unwrap();

    let resolved = unchecked(root.path(), &pacnew(Picked::Keep));

    assert!(matches!(
        resolved,
        Err(MergeError::Write(WriteError::Refused(_)))
    ));
    assert_eq!(read(&root, "etc/elsewhere").as_deref(), Some(NEW));
}

#[test]
fn the_step_fails_and_says_why_when_a_file_changed() {
    let root = system();
    fs::write(root.path().join("etc/pacman.conf.pacnew"), "other\n").unwrap();

    let (outcome, printed) = executed(root.path(), &pacnew(Picked::Keep));

    assert_failed(outcome);
    assert!(
        printed.contains("changed since they were compared"),
        "{printed}"
    );
}

#[test]
fn the_step_names_the_backup_after_a_write() {
    let root = system();
    let (outcome, printed) = executed(root.path(), &pacnew(Picked::Take));

    assert_eq!(outcome, Outcome::Succeeded);
    assert!(
        printed.contains(&format!("/{BACKUPS}/etc/pacman.conf")),
        "{printed}"
    );
}

#[test]
fn the_step_names_the_file_and_the_backup_when_only_the_sync_failed() {
    let mut events = Vec::new();

    let outcome = report(
        StepId::new(1),
        pacnew(Picked::Take).copy(),
        Err(WriteError::Unsynced(std::io::Error::other("I/O error")).into()),
        &mut events,
    );

    assert_failed(outcome);
    assert_eq!(
        printed(&events),
        format!(
            "wrote /etc/pacman.conf, the previous version is /{BACKUPS}/etc/pacman.conf, \
             but its folder could not be synced: I/O error. /etc/pacman.conf.pacnew stays\r\n"
        )
    );
}

#[test]
fn the_step_says_what_it_did_when_only_the_last_sync_failed() {
    let wrote = format!(
        "wrote /etc/pacman.conf, the previous version is /{BACKUPS}/etc/pacman.conf, \
         and removed /etc/pacman.conf.pacnew"
    );

    for (done, did) in [
        (Resolved::Removed, "removed /etc/pacman.conf.pacnew"),
        (
            Resolved::Moved,
            "moved /etc/pacman.conf.pacnew to /etc/pacman.conf",
        ),
        (Resolved::Written, wrote.as_str()),
    ] {
        let mut events = Vec::new();

        let outcome = report(
            StepId::new(1),
            pacnew(Picked::Take).copy(),
            Err(MergeError::Unsynced {
                done,
                cause: std::io::Error::other("I/O error"),
            }),
            &mut events,
        );

        assert_failed(outcome);
        assert_eq!(
            printed(&events),
            format!("{did}, but the folder could not be synced: I/O error\r\n")
        );
    }
}

#[test]
fn fetch_may_hand_out_a_copy_and_the_file_beside_it() {
    let root = system();
    let fetchable = |file| is_fetchable(root.path(), &path(file)).unwrap();

    assert!(fetchable("/etc/pacman.conf.pacnew"));
    assert!(fetchable("/etc/pacman.conf"));
    assert!(!fetchable("/etc/sudoers"));
    assert!(!fetchable("/etc/fstab.pacnew"));
}

#[test]
fn a_database_that_cannot_be_opened_is_no_refusal_of_the_file() {
    let root = tempfile::tempdir().unwrap();

    is_fetchable(root.path(), &path("/etc/pacman.conf.pacnew")).unwrap_err();
}

#[test]
fn a_snapshot_needs_snapper_and_its_root_configuration() {
    let root = tempfile::tempdir().unwrap();
    let place = |file: &str| {
        let file = root.path().join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    };

    assert_eq!(snapshot(root.path()), None);
    place("usr/bin/snapper");
    assert_eq!(snapshot(root.path()), None);
    place("etc/snapper/configs/root");

    assert_eq!(
        snapshot(root.path()).unwrap().to_string(),
        "snapper --no-dbus -c root create --cleanup-algorithm number --description 'Garuda Toolbox: before merging configuration files'"
    );
}

/// The run ended between the write and the removal of the copy.
#[test]
fn a_merge_that_was_cut_behind_its_write_only_removes_the_copy() {
    let merged = "Color\nParallelDownloads = 9\n";

    for (resolution, written) in [(Picked::Take, NEW), (Picked::Merged(text(merged)), merged)] {
        let root = system();
        fs::write(root.path().join("etc/pacman.conf"), written).unwrap();

        let done = unchecked(root.path(), &pacnew(resolution)).unwrap();

        assert_eq!(done, Resolved::Removed);
        assert_eq!(read(&root, "etc/pacman.conf").as_deref(), Some(written));
        assert_eq!(read(&root, "etc/pacman.conf.pacnew"), None);
    }
}

/// Edit: the copy is a newer one than the user saw.
#[test]
fn a_newer_copy_beside_the_wanted_text_stays() {
    let root = system();
    fs::write(root.path().join("etc/pacman.conf"), NEW).unwrap();
    fs::write(root.path().join("etc/pacman.conf.pacnew"), "newer\n").unwrap();

    let refused = unchecked(root.path(), &pacnew(Picked::Merged(text(NEW)))).unwrap_err();

    assert!(matches!(refused, MergeError::Write(WriteError::Changed)));
    assert_eq!(
        read(&root, "etc/pacman.conf.pacnew").as_deref(),
        Some("newer\n")
    );
}

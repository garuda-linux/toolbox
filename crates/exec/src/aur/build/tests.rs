use core::time::Duration;
use std::fs;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use toolbox_plan::{AUR_BUILT, AUR_CLONE, BuildRun, PackageName};

use super::{BuildError, prepare, remove_installed};
use crate::aur::build::BuildTools;
use crate::aur::built_folder;
use crate::aur::review::UnreviewedError;
use crate::aur::route::RouteProblemError;
use crate::test_support::{ada_home, git_program, mode, reviewed_clone};

const OCTOPI: &str = "octopi-git";

fn run() -> BuildRun {
    BuildRun::new("1a2b").unwrap()
}

fn clone_of(home: &Path) -> PathBuf {
    home.join(AUR_CLONE).join(OCTOPI)
}

fn prepare_now(home: &Path) -> Result<toolbox_pty::PtyCommand, BuildError> {
    let git = git_program();

    let octopi = PackageName::new(OCTOPI).unwrap();

    prepare(
        home,
        BuildTools {
            makepkg: Path::new("/usr/bin/makepkg"),
            git: git.as_path(),
        },
        &octopi,
        &run(),
        SystemTime::now(),
        &Arc::default(),
    )
}

#[track_caller]
fn refused_naming_the_clone(home: &Path) {
    let error = prepare_now(home).unwrap_err();

    assert!(
        error
            .to_string()
            .contains("~/.cache/garuda-toolbox/aur-clone/octopi-git"),
        "{error}"
    );
    assert!(!home.join(AUR_BUILT).exists());
}

#[test]
fn a_missing_clone_is_refused_by_name() {
    let (_root, home) = ada_home();

    refused_naming_the_clone(&home);
}

#[test]
fn a_linked_clone_is_refused_and_not_followed() {
    let (root, home) = ada_home();
    let target = root.path().join("target");
    fs::create_dir_all(home.join(AUR_CLONE)).unwrap();
    fs::create_dir_all(&target).unwrap();
    symlink(&target, clone_of(&home)).unwrap();

    refused_naming_the_clone(&home);
}

/// Root opens any folder, so run as root this checks nothing.
#[test]
fn a_clone_that_cannot_be_opened_is_named_with_why() {
    let (_root, home) = ada_home();
    fs::create_dir_all(clone_of(&home)).unwrap();
    fs::set_permissions(clone_of(&home), fs::Permissions::from_mode(0o000)).unwrap();

    let error = prepare_now(&home).unwrap_err();
    fs::set_permissions(clone_of(&home), fs::Permissions::from_mode(0o700)).unwrap();

    if !rustix::process::geteuid().is_root() {
        let text = error.to_string();

        assert!(!matches!(error, BuildError::NotAFolder(_)), "{text}");
        assert!(text.contains("aur-clone/octopi-git"), "{text}");
        assert!(text.contains("ermission denied"), "{text}");
    }
}

#[test]
fn a_group_writable_cache_is_refused_before_anything_is_made() {
    let (_root, home) = ada_home();
    reviewed_clone(&home, OCTOPI);
    fs::set_permissions(home.join(".cache"), fs::Permissions::from_mode(0o775)).unwrap();

    let error = prepare_now(&home).unwrap_err();

    assert!(
        matches!(&error, BuildError::Route(RouteProblemError::Shared(name)) if name == ".cache"),
        "{error}"
    );
    assert!(!home.join(AUR_BUILT).exists());
}

#[test]
fn the_helper_accepts_the_run_folder_it_gets() {
    let (root, home) = ada_home();
    reviewed_clone(&home, OCTOPI);
    prepare_now(&home).unwrap();

    let uid = toolbox_plan::AccountId::new(rustix::process::geteuid().as_raw()).unwrap();
    built_folder(root.path(), uid, Path::new("home/ada"), &run()).unwrap();
}

#[test]
fn old_run_folders_go_and_fresh_ones_and_links_stay() {
    let (root, home) = ada_home();
    reviewed_clone(&home, OCTOPI);
    let built = home.join(AUR_BUILT);
    let target = root.path().join("target");
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(built.join("old")).unwrap();
    fs::create_dir_all(built.join("fresh")).unwrap();
    fs::File::create(target.join("keep")).unwrap();
    symlink(&target, built.join("linked")).unwrap();

    let two_days_ago = SystemTime::now() - Duration::from_hours(48);
    fs::File::open(built.join("old"))
        .unwrap()
        .set_modified(two_days_ago)
        .unwrap();

    prepare_now(&home).unwrap();

    assert!(!built.join("old").exists());
    assert!(built.join("fresh").is_dir());
    assert!(built.join("1a2b").is_dir());
    assert!(built.join("linked").is_symlink());
    assert!(target.join("keep").exists());
}

#[test]
fn an_installed_run_goes_and_the_others_stay() {
    let (_root, home) = ada_home();
    let built = home.join(AUR_BUILT);
    fs::create_dir_all(built.join("1a2b")).unwrap();
    fs::create_dir_all(built.join("fresh")).unwrap();
    fs::File::create(built.join("1a2b/octopi-git-1-1-any.pkg.tar.zst")).unwrap();

    remove_installed(&home, &run()).unwrap();

    assert!(!built.join("1a2b").exists());
    assert!(built.join("fresh").is_dir());
}

#[test]
fn a_run_that_is_gone_already_is_no_error() {
    let (_root, home) = ada_home();

    remove_installed(&home, &run()).unwrap();

    fs::create_dir_all(home.join(AUR_BUILT)).unwrap();
    remove_installed(&home, &run()).unwrap();
}

/// No other umask is tried here, as every test of the process shares it.
#[test]
fn the_run_folder_is_0700() {
    let (_root, home) = ada_home();
    reviewed_clone(&home, OCTOPI);

    prepare_now(&home).unwrap();

    let folder = home.join(AUR_BUILT).join("1a2b");
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(
        fs::metadata(&folder).unwrap().uid(),
        rustix::process::geteuid().as_raw()
    );
}

fn git(folder: &Path, args: &[&str]) {
    let status = std::process::Command::new(git_program())
        .current_dir(folder)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args([
            "-c",
            "user.name=ada",
            "-c",
            "user.email=ada@example.invalid",
            "-c",
            "commit.gpgSign=false",
        ])
        .args(args)
        .status()
        .unwrap();

    assert!(status.success(), "git {args:?}");
}

#[test]
fn a_clone_that_moved_past_its_review_is_not_built() {
    let (_root, home) = ada_home();
    let clone = reviewed_clone(&home, OCTOPI);
    git(&clone, &["commit", "-q", "--allow-empty", "-m", "moved"]);

    let error = prepare_now(&home).unwrap_err();

    assert!(matches!(
        error,
        BuildError::Unreviewed {
            base: _,
            reason: UnreviewedError::Changed,
        }
    ));
    assert!(
        error
            .to_string()
            .contains("the build files changed after the review")
    );
}

#[test]
fn a_clone_never_reviewed_is_not_built() {
    let (_root, home) = ada_home();
    let clone = reviewed_clone(&home, OCTOPI);
    git(
        &clone,
        &["update-ref", "-d", "refs/garuda-toolbox/reviewed"],
    );

    let error = prepare_now(&home).unwrap_err();

    assert!(matches!(
        error,
        BuildError::Unreviewed {
            base: _,
            reason: UnreviewedError::NotReviewed,
        }
    ));
    assert!(error.to_string().contains("has no review yet"));
}

#[test]
fn a_tracked_file_changed_after_the_review_is_not_built() {
    let (_root, home) = ada_home();
    let clone = reviewed_clone(&home, OCTOPI);
    fs::write(clone.join("PKGBUILD"), "pkgname=octopi-git\n# edited\n").unwrap();

    let error = prepare_now(&home).unwrap_err();

    assert!(matches!(
        error,
        BuildError::Unreviewed {
            base: _,
            reason: UnreviewedError::Changed,
        }
    ));
}

#[test]
fn untracked_files_do_not_stop_a_reviewed_build() {
    let (_root, home) = ada_home();
    let clone = reviewed_clone(&home, OCTOPI);
    fs::write(clone.join("octopi-git.tar.gz"), "source").unwrap();

    prepare_now(&home).unwrap();
}

#[test]
fn a_failed_preparation_is_printed_once_and_is_no_source() {
    use core::error::Error as _;

    let error = BuildError::from(std::io::Error::other("disk full"));

    assert_eq!(error.to_string(), "cannot prepare the build run: disk full");
    assert!(error.source().is_none());
}

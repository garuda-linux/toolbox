//! `chaotic-mirrorlist` of the test repository is protected by its name
//! and pulled in by `toolbox-test-on-protected` alone, so `-s` would take
//! it along with that package.

use core::error::Error;
use std::process::Command;

use toolbox_plan::RootAction;
use toolbox_plan::protocol::Outcome;

use super::aur::{PACKAGE, build, built_file};
use super::{apply, apply_printed, failed, installed, packages, reset};
use crate::common::TestResult;

const GROUP: &str = "toolbox-test-set";

#[test]
#[ignore = "needs the Arch container"]
fn a_removal_that_takes_a_protected_dependency_along_is_refused() -> TestResult {
    reset()?;
    Command::new("pacman")
        .args(["-S", "--noconfirm", "toolbox-test-on-protected"])
        .status()?;
    assert!(installed("chaotic-mirrorlist"));

    let (removed, said) = apply_printed(vec![RootAction::RemovePackages {
        packages: packages(&["toolbox-test-on-protected"])?,
    }])?;

    assert!(
        matches!(
            removed.as_slice(),
            [Outcome::Failed {
                cause: _,
                cleanup_failed: _
            }]
        ),
        "{removed:?}"
    );
    assert!(
        said.contains("would also remove the protected chaotic-mirrorlist"),
        "{said}"
    );
    assert!(installed("toolbox-test-on-protected"));
    assert!(installed("chaotic-mirrorlist"));
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn an_orphan_removal_keeps_the_protected_dependency_it_frees() -> TestResult {
    reset()?;
    Command::new("pacman")
        .args(["-S", "--asdeps", "--noconfirm", "toolbox-test-on-protected"])
        .status()?;
    assert!(installed("chaotic-mirrorlist"));

    let removed = apply(vec![RootAction::RemoveOrphans])?;

    assert_eq!(removed, [Outcome::Succeeded]);
    assert!(!installed("toolbox-test-on-protected"));
    assert!(installed("chaotic-mirrorlist"), "kept, as protected");
    Ok(())
}

/// Installs a package that is a member of the pacman group [`GROUP`].
/// `lines` are more of its PKGBUILD.
fn install_member(run: &str, lines: &str) -> TestResult {
    reset()?;
    build(run, &format!("groups=({GROUP})\n{lines}"))?;
    Command::new("pacman")
        .args(["-U", "--noconfirm"])
        .arg(built_file(run)?)
        .status()?;

    Ok(())
}

fn make_room_for_group() -> Result<(Vec<Outcome>, String), Box<dyn Error>> {
    apply_printed(vec![RootAction::MakeRoom {
        packages: packages(&[GROUP])?,
    }])
}

#[test]
#[ignore = "needs the Arch container"]
fn making_room_removes_the_members_of_a_group() -> TestResult {
    install_member("group1", "")?;
    assert!(installed(PACKAGE));

    let (removed, said) = make_room_for_group()?;

    assert_eq!(removed, [Outcome::Succeeded], "{said}");
    assert!(!installed(PACKAGE));
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn making_room_refuses_a_group_with_a_protected_member() -> TestResult {
    install_member("group2", "pkgname=chaotic-mirrorlist")?;
    assert!(installed("chaotic-mirrorlist"));

    let (removed, said) = make_room_for_group()?;

    assert!(failed(&removed), "{removed:?}");
    assert!(
        said.contains("would also remove the protected chaotic-mirrorlist"),
        "{said}"
    );
    assert!(installed("chaotic-mirrorlist"));
    Ok(())
}

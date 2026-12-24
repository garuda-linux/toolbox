//! A swap of two conflicting packages, against pacman in the Arch test
//! image. `toolbox-test-swap` needs `toolbox-test-dep` as the old
//! `toolbox-test-a` does, and `-s` takes that dependency along.

use core::error::Error;
use std::path::Path;
use std::process::Command;

use toolbox_plan::RootAction;
use toolbox_plan::protocol::Outcome;

use super::{apply, installed, packages, reset};
use crate::common::TestResult;

const NEW: &str = "toolbox-test-swap-1.0-1-any.pkg.tar.zst";
const DEPENDENCY: &str = "toolbox-test-dep-1.0-1-any.pkg.tar.zst";
const VIEW: &str = "/run/garuda-toolbox-helper.db";

/// Installs `names` on the system [`reset`] leaves.
pub fn install(names: &[&str]) -> TestResult {
    reset()?;
    Command::new("pacman")
        .args(["-S", "--noconfirm"])
        .args(names)
        .status()?;

    assert!(names.iter().all(|name| installed(name)));
    Ok(())
}

/// The three steps of a swap, as the planner orders them.
pub fn swap(old: &str, new: &str) -> Result<Vec<RootAction>, Box<dyn Error>> {
    let (old, new) = (packages(&[old])?, packages(&[new])?);

    Ok(vec![
        RootAction::DownloadPackages {
            packages: new.clone(),
            removed: old.clone(),
        },
        RootAction::RemovePackages { packages: old },
        RootAction::InstallPackages { packages: new },
    ])
}

/// The old package installed, and an empty package cache.
fn old_installed() -> TestResult {
    install(&["toolbox-test-a"])?;

    for file in [NEW, DEPENDENCY] {
        let cached = Path::new("/var/cache/pacman/pkg").join(file);
        if cached.exists() {
            std::fs::remove_file(cached)?;
        }
    }

    Ok(())
}

/// The swap removes nothing while the repository lacks `file`.
fn removes_nothing_without(file: &str) -> TestResult {
    old_installed()?;

    let served = Path::new("/srv/toolbox-test").join(file);
    let away = Path::new("/srv/toolbox-test-older").join(file);

    std::fs::rename(&served, &away)?;
    let outcomes = apply(swap("toolbox-test-a", "toolbox-test-swap")?);
    std::fs::rename(&away, &served)?;

    let outcomes = outcomes?;

    assert!(
        matches!(
            outcomes.as_slice(),
            [Outcome::Failed {
                cause: _,
                cleanup_failed: _
            }]
        ),
        "{outcomes:?}"
    );
    assert!(installed("toolbox-test-a") && installed("toolbox-test-dep"));
    assert!(!Path::new(VIEW).exists());
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn a_swap_installs_the_new_package() -> TestResult {
    old_installed()?;

    let outcomes = apply(swap("toolbox-test-a", "toolbox-test-swap")?)?;

    assert_eq!(outcomes, [const { Outcome::Succeeded }; 3]);
    assert!(!installed("toolbox-test-a"));
    assert!(installed("toolbox-test-swap") && installed("toolbox-test-dep"));
    assert!(!Path::new(VIEW).exists());
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn a_swap_whose_package_cannot_be_downloaded_removes_nothing() -> TestResult {
    removes_nothing_without(NEW)
}

/// The dependency is installed when the download runs, and goes with the
/// old package.
#[test]
#[ignore = "needs the Arch container"]
fn a_swap_whose_shared_dependency_cannot_be_downloaded_removes_nothing() -> TestResult {
    removes_nothing_without(DEPENDENCY)
}

//! The removal of pacman's lock among the processes of a real system.

use std::fs::{self, File};
use std::path::Path;
use std::process::Command;

use toolbox_plan::RootAction;
use toolbox_plan::protocol::Outcome;

use super::{apply, apply_printed, failed};
use crate::common::TestResult;

const LOCK: &str = "/var/lib/pacman/db.lck";

#[test]
#[ignore = "needs the Arch container"]
fn the_database_lock_is_removed_when_pacman_does_not_run() -> TestResult {
    fs::write(LOCK, "")?;

    assert_eq!(
        apply(vec![RootAction::RemoveDatabaseLock])?,
        [Outcome::Succeeded]
    );
    assert!(!Path::new(LOCK).exists());
    assert_eq!(
        apply(vec![RootAction::RemoveDatabaseLock])?,
        [Outcome::Skipped],
        "no lock left"
    );
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn a_lock_a_process_has_open_stays() -> TestResult {
    let held = File::create(LOCK)?;

    let (outcomes, said) = apply_printed(vec![RootAction::RemoveDatabaseLock])?;

    assert!(
        failed(&outcomes) && said.contains("holds the pacman lock"),
        "{said}"
    );
    assert!(Path::new(LOCK).exists());

    drop(held);
    fs::remove_file(LOCK)?;
    Ok(())
}

/// One child is dead and not waited for, and others start programs that end
/// while the helper looks at them.
#[test]
#[ignore = "needs the Arch container"]
fn processes_that_end_do_not_keep_the_lock() -> TestResult {
    let mut dead = Command::new("true").spawn()?;
    let mut busy = Vec::new();
    for _ in 0..8_u8 {
        let mut shell = Command::new("sh");
        shell.args(["-c", "while :; do /usr/bin/true; done"]);
        busy.push(shell.spawn()?);
    }

    let mut runs = Vec::new();
    for _ in 0..50_u8 {
        fs::write(LOCK, "")?;

        runs.push(apply(vec![RootAction::RemoveDatabaseLock]));
    }

    for child in &mut busy {
        child.kill()?;
        child.wait()?;
    }

    dead.wait()?;

    for outcomes in runs {
        assert_eq!(outcomes?, [Outcome::Succeeded]);
    }

    Ok(())
}

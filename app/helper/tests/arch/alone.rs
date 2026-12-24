use core::time::Duration;
use std::fs::File;
use std::os::unix::fs::MetadataExt as _;
use std::thread;

use toolbox_plan::RootAction;
use toolbox_plan::protocol::{Event, Mode, Outcome};

use super::common::{TestResult, events, helper, outcomes, request};

const LOCK: &str = "/run/garuda-toolbox-helper.lock";

/// The lock of another helper, which ends a moment later. A dry run does
/// not wait for it.
#[test]
#[ignore = "changes the system, runs in the Arch container"]
fn a_helper_waits_for_the_one_that_runs() -> TestResult {
    let first = helper(
        &["apply"],
        &request(Mode::Run, vec![RootAction::RemoveOrphans])?,
    )?;

    assert!(!events(&first)?.contains(&Event::OthersRun));

    let lock = File::options().write(true).open(LOCK)?;
    let made = lock.metadata()?;
    assert_eq!((made.uid(), made.mode() & 0o777), (0, 0o600));
    lock.lock()?;

    let dry = helper(
        &["apply"],
        &request(Mode::DryRun, vec![RootAction::RemoveOrphans])?,
    )?;

    assert_eq!(outcomes(&dry)?, [Outcome::Skipped]);

    let running = thread::Builder::new()
        .name("running-helper".to_owned())
        .spawn(move || {
            thread::sleep(Duration::from_secs(1));
            drop(lock);
        })?;

    let second = helper(
        &["apply"],
        &request(Mode::Run, vec![RootAction::RemoveOrphans])?,
    )?;

    running
        .join()
        .map_err(|_panic| "the lock's thread stopped")?;
    assert_eq!(events(&second)?.first(), Some(&Event::OthersRun));
    assert_eq!(outcomes(&second)?.len(), 1);
    assert!(second.status.success(), "{}", second.stderr);
    Ok(())
}

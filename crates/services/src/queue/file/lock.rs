//! Who else has the queue's file now.

use std::path::{Path, PathBuf};

use toolbox_config::RUN_LOCK;
use toolbox_core::SavedChanges;

use super::text;
use crate::run_lock::is_held;

/// The lock of the queue at `path`, held until the file is dropped. A
/// command holds it from its read to its write, `queue apply` for the
/// whole run. The lock file stays, as removing it would race.
///
/// # Errors
///
/// When the lock file cannot be opened or locked.
#[cfg(any(test, feature = "testing", feature = "selftest"))]
pub fn lock(path: &Path) -> std::io::Result<std::fs::File> {
    toolbox_fs::locked(&lock_path(path))
}

/// Whether another program applies the queue at `path` now.
///
/// That is a command that holds its lock, or a window out of reach that runs
/// the changes marked there as started. The window then neither restores the
/// queue nor applies one, so no change runs twice. A direct change that holds
/// `run.lock` beside an old cut mark counts too, until it ends.
pub fn applied_elsewhere(path: &Path) -> bool {
    is_held(&lock_path(path)) || (is_held(&path.with_file_name(RUN_LOCK)) && has_started(path))
}

fn has_started(path: &Path) -> bool {
    text(path)
        .ok()
        .flatten()
        .and_then(|text| SavedChanges::parse(&text).ok())
        .is_some_and(|saved| {
            saved
                .changes
                .iter()
                .any(|change| change.outcome.is_started())
        })
}

pub fn lock_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".lock");
    name.into()
}

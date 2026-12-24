//! One change at a time: a command waits for the run of the window or of
//! another command.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::fs::File;
use std::io::{self, Write as _};
use std::path::Path;

use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_config::Paths;
use toolbox_services::run_lock;

use super::said::OTHERS_RUN;
use crate::interrupt::{self, Stopper};
use crate::out::{Json, OutputSettings, warn};

/// How long a wait rests between two tries. A signal ends the rest.
const TRY_AGAIN: Duration = Duration::from_millis(100);

/// Waits until no other run changes the system, and keeps the next one
/// out until the lock is dropped. Without a home or a lock file the
/// change goes on, without the file after a warning.
///
/// # Errors
///
/// The exit of a signal that came while it waited.
pub fn hold_run(runtime: &Handle, settings: OutputSettings) -> Result<Option<File>, Exit> {
    let Some(path) = Paths::from_process().run_lock_file() else {
        return Ok(None);
    };

    let stopper = Stopper::new(interrupt::listen(runtime));
    let waits = || say_waiting(settings, OTHERS_RUN);
    held(&path, stopper, waits, |note| warn(settings, note))
}

/// Says that the command waits, as a plain line or in the form of its
/// `--json`. A silent wait looks like a hang.
pub fn say_waiting(settings: OutputSettings, waits: &str) {
    if settings.json == Json::Off {
        writeln!(io::stderr(), "{waits}").ok();
    } else {
        warn(settings, waits);
    }
}

/// The lock at `path` once no other holder has it, or the exit of the
/// signal that ended the wait. Only a wait calls `stopper` and `waits`.
///
/// # Errors
///
/// When the lock file cannot be opened or locked.
pub fn lock_or_stop(
    path: &Path,
    stopper: impl FnOnce() -> Stopper,
    waits: impl FnOnce(),
) -> io::Result<Result<File, Exit>> {
    if let Some(free) = run_lock::try_hold(path)? {
        return Ok(Ok(free));
    }

    let stopper = stopper();
    let goes_on = || {
        stopper.woken().recv_timeout(TRY_AGAIN).ok();
        stopper.signalled().is_none()
    };

    let lock = run_lock::hold(path, waits, goes_on)?;
    Ok(lock.ok_or_else(|| stopper.exit()))
}

fn held(
    path: &Path,
    stopper: Stopper,
    waits: impl FnOnce(),
    unlocked: impl FnOnce(&str),
) -> Result<Option<File>, Exit> {
    lock_or_stop(path, || stopper, waits)
        .inspect_err(|error| {
            unlocked(&format!(
                "cannot tell whether other changes run, {} could not be locked: {error}",
                path.display()
            ));
        })
        .ok()
        .transpose()
}

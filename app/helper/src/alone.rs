//! One helper changes the system at a time. The app holds `run.lock`,
//! which ends with the app, while the helper of a killed app still
//! finishes its step.

#[cfg(test)]
mod tests;

use std::fs::{File, TryLockError};
use std::io;
use std::path::Path;

use rustix::fs::{Mode, OFlags};
use toolbox_exec::{EventSink, PtyRunner};
use toolbox_plan::protocol::Event;

/// Only root may write to `/run`, so nobody can put a link or a file of
/// their own here.
pub const LOCK: &str = "/run/garuda-toolbox-helper.lock";

/// The lock at `path` once no other helper has it, kept until the process
/// ends. While another one has it, the app is told and `runner` heeds a
/// cancel, a finish, a signal and a closed stdin, which end the wait.
///
/// `None` after such a stop, and when the lock cannot be made or taken: a
/// broken `/run` must not keep the system from being repaired.
pub fn hold(path: &Path, runner: &mut PtyRunner, sink: &mut dyn EventSink) -> Option<File> {
    let file = open(path)
        .inspect_err(|error| log::warn!("cannot tell whether another helper runs: {error}"))
        .ok()?;

    let mut told = false;
    let locked = runner.wait_for(|| match file.try_lock() {
        Ok(()) => Some(true),
        Err(TryLockError::WouldBlock) => {
            if !told {
                sink.send(Event::OthersRun);
                told = true;
            }

            None
        }
        Err(TryLockError::Error(error)) => {
            log::warn!("cannot tell whether another helper runs: {error}");

            Some(false)
        }
    });

    (locked == Some(true)).then_some(file)
}

/// For root alone: whoever can open the file can lock it, and a lock held
/// by any user would keep every run out.
fn open(path: &Path) -> io::Result<File> {
    let flags = OFlags::CREATE | OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let file = rustix::fs::open(path, flags, Mode::RUSR | Mode::WUSR)?;

    Ok(File::from(file))
}

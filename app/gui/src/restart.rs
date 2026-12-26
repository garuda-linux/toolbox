//! Starts the app again in place of the closed window, for an app that was
//! updated while it was open.

#[cfg(test)]
mod tests;

use core::sync::atomic::{AtomicBool, Ordering};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

/// The window asks as it closes, `main` starts the app once the runtime and
/// the bus name are gone.
static ASKED: AtomicBool = AtomicBool::new(false);

pub(crate) fn ask() {
    ASKED.store(true, Ordering::Relaxed);
}

/// The end of a window that closed well: the installed app in this process's
/// place when the window asked for it.
pub fn finish() -> ExitCode {
    if !ASKED.load(Ordering::Relaxed) {
        return ExitCode::SUCCESS;
    }

    let error = match std::env::current_exe() {
        Ok(running) => Command::new(installed(running)).exec(),
        Err(error) => error,
    };

    tracing::error!("cannot start the app again: {error}");
    ExitCode::FAILURE
}

/// Where the update put the new program. Linux marks the path of a running
/// one that was replaced.
fn installed(running: PathBuf) -> PathBuf {
    let path = running.into_os_string().into_vec();
    let path = path.strip_suffix(b" (deleted)").unwrap_or(&path);
    PathBuf::from(OsString::from_vec(path.to_vec()))
}

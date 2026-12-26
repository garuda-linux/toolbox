//! One run changes the system at a time.
//!
//! The window's plan, `queue apply` and a direct change of the command
//! line hold this lock, so none meets another at pacman's lock or in one
//! unit. A command waits for it, the window refuses.

#[cfg(test)]
mod tests;

use std::fs::{File, TryLockError};
use std::io::{self, ErrorKind, Write as _};
use std::path::Path;

/// The lock at `path` once no other run has it, calling `waits` first
/// when one does. It goes with the returned file. `None` once `goes_on`,
/// which waits a moment between two tries, ends the wait.
///
/// # Errors
///
/// When the lock file cannot be opened or locked.
pub fn hold(
    path: &Path,
    waits: impl FnOnce(),
    mut goes_on: impl FnMut() -> bool,
) -> io::Result<Option<File>> {
    if let Some(held) = try_hold(path)? {
        return Ok(Some(held));
    }

    waits();

    while goes_on() {
        if let Some(held) = try_hold(path)? {
            return Ok(Some(held));
        }
    }

    Ok(None)
}

/// Marks `held` as a run that goes on. The mark outlives a program that is
/// killed, unlike the lock.
///
/// # Errors
///
/// When the lock file cannot be written.
pub(crate) fn mark(mut held: &File) -> io::Result<()> {
    held.set_len(0)?;
    held.write_all(b"runs\n")
}

/// Takes the mark of a run that ended.
///
/// # Errors
///
/// When the lock file cannot be written.
pub(crate) fn clear(held: &File) -> io::Result<()> {
    held.set_len(0)
}

/// Whether the last marked run was cut off, and takes its mark. While
/// another run has the lock that is not known yet, so `false`.
///
/// # Errors
///
/// When the lock file cannot be opened, locked or written.
pub(crate) fn was_cut(path: &Path) -> io::Result<bool> {
    let Some(held) = try_hold(path)? else {
        return Ok(false);
    };

    let marked = held.metadata()?.len() > 0;
    if marked {
        clear(&held)?;
    }

    Ok(marked)
}

/// `None` while another run has the lock.
///
/// # Errors
///
/// When the lock file cannot be opened or locked.
pub fn try_hold(path: &Path) -> io::Result<Option<File>> {
    toolbox_fs::try_locked(path)
}

/// Whether a program holds the lock at `path` now. A lock that cannot be
/// tried counts as free and gets a line in the log.
pub fn is_held(path: &Path) -> bool {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return false,
        Err(error) => {
            tracing::warn!("cannot tell whether another program runs: {error}");
            return false;
        }
    };

    match file.try_lock_shared() {
        Ok(()) => false,
        Err(TryLockError::WouldBlock) => true,
        Err(TryLockError::Error(error)) => {
            tracing::warn!("cannot tell whether another program runs: {error}");
            false
        }
    }
}

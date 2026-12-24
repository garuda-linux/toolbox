//! A lock file of its own beside what it guards.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use rustix::fs::OFlags;

/// The lock file at `path`, locked once no other holder has it. The lock
/// goes with the returned file.
///
/// # Errors
///
/// When the folder or the file cannot be made, or the lock fails.
pub fn locked(path: &Path) -> io::Result<File> {
    let file = lock_file(path)?;

    file.lock()?;
    Ok(file)
}

/// [`locked`] without the wait: `None` while another holder has the lock.
///
/// # Errors
///
/// As [`locked`].
pub fn try_locked(path: &Path) -> io::Result<Option<File>> {
    let file = lock_file(path)?;

    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// `path` opened for its owner alone, its folder made first, not locked
/// yet. The file stays, as removing it would race. Without `NONBLOCK` a
/// pipe in its place would wait for a reader.
///
/// # Errors
///
/// When the folder or the file cannot be made, or `path` is a pipe.
fn lock_file(path: &Path) -> io::Result<File> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }

    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .custom_flags(OFlags::NONBLOCK.bits().cast_signed())
        .open(path)
}

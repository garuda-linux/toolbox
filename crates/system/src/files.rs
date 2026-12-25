//! Text is read lossily: one stray byte in a comment field of
//! `/etc/passwd` must not hide every account.

#[cfg(test)]
mod tests;

use std::fs::DirEntry;
use std::os::unix::fs::FileTypeExt as _;
use std::path::Path;
use std::{fs, io};

use crate::error::{ProbeError, from_io};

/// A file the source cannot do without. Missing means unavailable.
pub fn read(path: &Path) -> Result<String, ProbeError> {
    read_text(path).map_err(|error| from_io(path.display(), error))
}

/// A file whose absence is an answer of its own.
pub fn read_optional(path: &Path) -> Result<Option<String>, ProbeError> {
    toolbox_fs::absent_as_none(read_text(path)).map_err(|error| from_io(path.display(), error))
}

/// What was read at `path`, for a reader that can do without it. A failure
/// other than a missing file is logged and counts as missing.
pub fn present<T>(path: &Path, result: io::Result<T>) -> Option<T> {
    toolbox_fs::absent_as_none(result).unwrap_or_else(|error| {
        tracing::warn!("{} counts as missing: {error}", path.display());
        None
    })
}

/// Everything in `folder`. A listing that breaks off half way is an error,
/// as its part would pass for all of it.
pub fn entries(folder: &Path) -> Result<Vec<DirEntry>, ProbeError> {
    fs::read_dir(folder)
        .and_then(Iterator::collect)
        .map_err(|error| from_io(folder.display(), error))
}

/// The text of `path`, lossy, with the error kind kept for callers that
/// tell a missing file from an unreadable one. A named pipe is refused, as
/// its read would wait for a writer. A device is not: a file masked with a
/// link to `/dev/null` reads as empty.
pub fn read_lossy(path: &Path) -> io::Result<String> {
    if fs::metadata(path)?.file_type().is_fifo() {
        return Err(io::Error::other("it is no regular file"));
    }

    Ok(toolbox_plan::lines::lossy(fs::read(path)?))
}

/// [`read_lossy`], refusing a file with a NUL byte. No text holds one, and
/// its readers would find nothing in such a file and call that the answer.
fn read_text(path: &Path) -> io::Result<String> {
    let text = read_lossy(path)?;
    if text.contains('\0') {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "it is no text"));
    }

    Ok(text)
}

//! Reads that end: of a regular file, up to a limit, or of a file that may
//! be missing.

#[cfg(test)]
mod tests;

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Refuses a file whose read may never end: a FIFO, a device, a folder.
///
/// # Errors
///
/// When `path` leads to no regular file or cannot be looked at.
pub fn require_regular(path: &Path) -> io::Result<()> {
    if std::fs::metadata(path)?.is_file() {
        Ok(())
    } else {
        Err(io::Error::other("it is no regular file"))
    }
}

/// The text of the regular file `path`, see [`require_regular`].
///
/// # Errors
///
/// As [`require_regular`], and when the file cannot be read or is no UTF-8.
pub fn read_regular(path: &Path) -> io::Result<String> {
    require_regular(path)?;
    std::fs::read_to_string(path)
}

/// `None` in place of the error for a file that does not exist.
///
/// # Errors
///
/// Every other error of `result`.
pub fn absent_as_none<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The whole file `path`, at most `limit` bytes.
///
/// # Errors
///
/// [`io::ErrorKind::FileTooLarge`] when it holds more, and when it cannot be
/// opened or read.
pub fn read_whole(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    read_capped(File::open(path)?, limit)?.ok_or_else(|| io::ErrorKind::FileTooLarge.into())
}

/// At most `limit` bytes of `reader`, `None` when it holds more. One byte
/// past the limit is read to tell the two apart, never more.
///
/// The buffer grows while it reads and frees what it outgrew unwiped, so a
/// secret goes through [`read_capped_secret`].
///
/// # Errors
///
/// When reading fails.
pub fn read_capped<B>(reader: impl Read, limit: usize) -> io::Result<Option<B>>
where
    B: Default + AsMut<Vec<u8>>,
{
    capped_into(B::default(), reader, limit)
}

/// [`read_capped`] into `limit + 1` bytes reserved before the first read.
///
/// The buffer never grows, so it leaves no freed copy of a prefix behind.
/// A `B` that wipes itself on drop then keeps the secret from lingering,
/// also when the read fails or runs past the limit.
///
/// # Errors
///
/// When the buffer cannot be reserved or reading fails.
pub fn read_capped_secret<B>(reader: impl Read, limit: usize) -> io::Result<Option<B>>
where
    B: Default + AsMut<Vec<u8>>,
{
    let mut content = B::default();
    content
        .as_mut()
        .try_reserve_exact(limit.saturating_add(1))?;

    capped_into(content, reader, limit)
}

fn capped_into<B>(mut content: B, reader: impl Read, limit: usize) -> io::Result<Option<B>>
where
    B: AsMut<Vec<u8>>,
{
    let cap = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    let read = reader.take(cap).read_to_end(content.as_mut())?;

    Ok((read <= limit).then_some(content))
}

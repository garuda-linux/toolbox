use std::io;
use std::os::fd::OwnedFd;

use super::read_file;

/// The Console shows it after the file's name, so it says what to do.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error(
    "line {line} holds a character that is not saved as UTF-8, so the file stays as it is. \
     Save it as UTF-8 in an editor and try again"
)]
struct NotTextError {
    line: usize,
}

/// [`read_file`] as UTF-8 text.
///
/// # Errors
///
/// As [`read_file`], and when the content is not UTF-8.
pub fn read_text(dir: &OwnedFd, name: &str) -> io::Result<Option<String>> {
    read_file(dir, name)?
        .map(|bytes| {
            String::from_utf8(bytes)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, not_text(&error)))
        })
        .transpose()
}

fn not_text(error: &std::string::FromUtf8Error) -> NotTextError {
    let read = error
        .as_bytes()
        .iter()
        .take(error.utf8_error().valid_up_to());

    NotTextError {
        line: read.filter(|byte| **byte == b'\n').count() + 1,
    }
}

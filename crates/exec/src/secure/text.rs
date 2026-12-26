use std::io;
use std::os::fd::OwnedFd;

use toolbox_fs::Backup;

use super::read_file;
use super::write::{SaveError, remove_unread, replace_esp_file, replace_unread};

/// The Console shows it after the file's name, so it says what to do.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error(
    "line {line} holds a character that is not saved as UTF-8, so the file stays as it is. \
     Save it as UTF-8 in an editor and try again"
)]
struct NotTextError {
    line: usize,
}

/// A system file as it was read. It is written back only through itself, so
/// no edit misses the read or lands in another file.
#[derive(Debug)]
pub struct SystemText {
    dir: OwnedFd,
    name: &'static str,
    text: Option<String>,
}

impl SystemText {
    /// `None` for a file that does not exist.
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// As [`replace_unread`].
    ///
    /// # Errors
    ///
    /// As [`replace_unread`].
    pub fn replace(self, wanted: &str, backup: Option<&str>) -> Result<Backup, SaveError> {
        replace_unread(&self.dir, self.name, wanted.as_bytes(), backup)
    }

    /// FAT has no hard links, so the text that was read becomes `backup` as
    /// a copy. A missing file leaves none.
    ///
    /// # Errors
    ///
    /// [`SaveError`] when a write or the sync of the folder fails.
    pub fn replace_on_esp(self, wanted: &str, backup: &str) -> Result<(), SaveError> {
        let old = self.text.as_deref().map(|old| (backup, old.as_bytes()));

        replace_esp_file(&self.dir, self.name, wanted.as_bytes(), old)
    }

    /// As [`remove_unread`].
    ///
    /// # Errors
    ///
    /// As [`remove_unread`].
    pub fn remove(self) -> Result<bool, SaveError> {
        remove_unread(&self.dir, &[self.name])
    }
}

/// Takes `dir` along, as the file is written back into the same one.
///
/// # Errors
///
/// As [`read_file`], and when the content is not UTF-8.
pub fn read_text(dir: OwnedFd, name: &'static str) -> io::Result<SystemText> {
    let text = read_file(&dir, name)?
        .map(|bytes| {
            String::from_utf8(bytes)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, not_text(&error)))
        })
        .transpose()?;

    Ok(SystemText { dir, name, text })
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

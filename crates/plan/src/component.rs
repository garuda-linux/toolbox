//! The rules every checked path shares.

#[cfg(test)]
mod tests;

use crate::shown::Shown;

/// The longest file name Linux takes.
pub const MAX_NAME_BYTES: usize = 255;

/// What a path breaks of the rules all path types share. Each path error
/// wraps it, so the sentence starts with the type's own name.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidPathShapeError {
    #[error("is empty")]
    Empty,
    #[error("is longer than {max} bytes")]
    TooLong { max: usize },
    #[error("contains `{}`", crate::shown::ShownChar(*.0))]
    InvalidCharacter(char),
    #[error("`{}` has an empty, overlong, `.` or `..` component", Shown::new(.0))]
    InvalidComponent(String),
}

/// The shared rules of one path type: its longest path and the characters
/// it refuses besides the [hidden](toolbox_text::is_hidden) ones.
#[derive(Clone, Copy, Debug)]
pub struct PathShape {
    max: usize,
    refuses: fn(char) -> bool,
}

impl PathShape {
    pub const fn new(max: usize) -> Self {
        Self {
            max,
            refuses: |_| false,
        }
    }

    pub const fn refusing(self, refuses: fn(char) -> bool) -> Self {
        Self { refuses, ..self }
    }

    /// The rules on the whole text. Checked before anything that quotes
    /// the value, so an escape sequence never reaches a message.
    pub fn check_text(self, value: &str) -> Result<(), InvalidPathShapeError> {
        if value.is_empty() {
            return Err(InvalidPathShapeError::Empty);
        }

        if value.len() > self.max {
            return Err(InvalidPathShapeError::TooLong { max: self.max });
        }

        value
            .chars()
            .find(|character| toolbox_text::is_hidden(*character) || (self.refuses)(*character))
            .map_or(Ok(()), |character| {
                Err(InvalidPathShapeError::InvalidCharacter(character))
            })
    }
}

/// Whether every `/`-separated part of `path` is neither empty, `.` nor
/// `..`, so the path names one place and never climbs out of its root.
pub fn has_plain_components(path: &str) -> bool {
    path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// The rules on the parts of `value` after its leading `/`, if it has one,
/// which every path type shares.
pub fn check_parts(value: String) -> Result<String, InvalidPathShapeError> {
    let parts = value.strip_prefix('/').unwrap_or(&value);

    if has_plain_components(parts) && parts.split('/').all(|part| part.len() <= MAX_NAME_BYTES) {
        Ok(value)
    } else {
        Err(InvalidPathShapeError::InvalidComponent(value))
    }
}

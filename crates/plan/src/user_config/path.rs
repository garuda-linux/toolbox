//! The value objects of a user config edit: a file below the home and the
//! words that name an INI group, an INI key, its values or a JSON key.

#[cfg(test)]
mod tests;

use crate::component::{InvalidPathShapeError, PathShape, check_parts};
use crate::shown::Shown;

/// Deeper than any config file below a home.
pub const MAX_PATH_BYTES: usize = 1024;

const SHAPE: PathShape = PathShape::new(MAX_PATH_BYTES);

/// Longer than any group, key or value a toggle needs.
const MAX_WORD_BYTES: usize = 255;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidHomePathError {
    #[error("the home path {0}")]
    Shape(InvalidPathShapeError),
    #[error("the home path `{}` is absolute, it must be relative to the home", Shown::new(.0))]
    Absolute(String),
}

impl From<InvalidPathShapeError> for InvalidHomePathError {
    fn from(shape: InvalidPathShapeError) -> Self {
        Self::Shape(shape)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidConfigWordError {
    #[error("the config word is empty")]
    Empty,
    #[error("the config word is longer than {max} bytes")]
    TooLong { max: usize },
    #[error("the config word contains `{}`", crate::shown::ShownChar(*.0))]
    InvalidCharacter(char),
    #[error("the config word `{}` starts or ends with a blank", Shown::new(.0))]
    Padded(String),
}

/// A file below the user's home, such as `.config/kwinrc`. Relative, so
/// it cannot name a file elsewhere, and without `..`, so it cannot climb
/// out of the home.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HomePath(String);

validated_string!(HomePath, InvalidHomePathError, no_display);

/// One INI group, key or value, or a JSON key. A single printable line
/// without the characters that structure an INI file, so writing it can
/// never start a new group or entry.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConfigWord(String);

validated_string!(ConfigWord, InvalidConfigWordError);

impl HomePath {
    /// # Errors
    ///
    /// [`InvalidHomePathError`] for an empty, overlong or absolute path, one with
    /// a [hidden](toolbox_text::is_hidden) character, or one with an empty,
    /// `.` or `..` component.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidHomePathError> {
        let value = value.into();

        SHAPE.check_text(&value)?;

        if value.starts_with('/') {
            return Err(InvalidHomePathError::Absolute(value));
        }

        Ok(Self(check_parts(value)?))
    }

    /// A file directly in this folder, as the page lists them.
    ///
    /// # Errors
    ///
    /// [`InvalidHomePathError`] when `name` is no single plain component or the
    /// result breaks a rule of the type.
    pub fn join(&self, name: &str) -> Result<Self, InvalidHomePathError> {
        if name.contains('/') {
            return Err(InvalidPathShapeError::InvalidComponent(name.to_owned()).into());
        }

        Self::new(format!("{}/{name}", self.0))
    }
}

impl ConfigWord {
    /// # Errors
    ///
    /// [`InvalidConfigWordError`] for an empty or overlong word, one with a
    /// [hidden](toolbox_text::is_hidden) character, `[`, `]`, `=` or `#`, or
    /// blanks around it.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidConfigWordError> {
        let value = value.into();

        if value.is_empty() {
            return Err(InvalidConfigWordError::Empty);
        }

        if value.len() > MAX_WORD_BYTES {
            return Err(InvalidConfigWordError::TooLong {
                max: MAX_WORD_BYTES,
            });
        }

        // A bidi override or a zero-width character would show a word other
        // than the one written to the file.
        if let Some(character) = value
            .chars()
            .find(|character| toolbox_text::is_hidden(*character) || "[]=#".contains(*character))
        {
            return Err(InvalidConfigWordError::InvalidCharacter(character));
        }

        if value.trim() != value {
            return Err(InvalidConfigWordError::Padded(value));
        }

        Ok(Self(value))
    }
}

/// As the user knows the file: `~/.config/kwinrc`.
impl core::fmt::Display for HomePath {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "~/{}", self.0)
    }
}

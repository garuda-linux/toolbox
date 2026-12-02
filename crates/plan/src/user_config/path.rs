//! The value objects of a user config edit: a file below the home and the
//! words that name an INI group, an INI key, its values or a JSON key.

#[cfg(test)]
mod tests;

use crate::component::{InvalidPathShape, PathShape, check_parts};
use crate::shown::Shown;

/// Deeper than any config file below a home.
pub const MAX_PATH_BYTES: usize = 1024;

const SHAPE: PathShape = PathShape::new(MAX_PATH_BYTES);

/// Longer than any group, key or value a toggle needs.
const MAX_WORD_BYTES: usize = 255;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidHomePath {
    #[error("the home path {0}")]
    Shape(InvalidPathShape),
    #[error("the home path `{}` is absolute, it must be relative to the home", Shown::new(.0))]
    Absolute(String),
}

impl From<InvalidPathShape> for InvalidHomePath {
    fn from(shape: InvalidPathShape) -> Self {
        Self::Shape(shape)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidConfigWord {
    #[error("the config word is empty")]
    Empty,
    #[error("the config word is longer than {max} bytes")]
    TooLong { max: usize },
    #[error("the config word contains `{}`", .0.escape_debug())]
    InvalidCharacter(char),
    #[error("the config word `{}` starts or ends with a blank", Shown::new(.0))]
    Padded(String),
}

/// A file below the user's home, such as `.config/kwinrc`. Relative, so
/// it cannot name a file elsewhere, and without `..`, so it cannot climb
/// out of the home.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HomePath(String);

validated_string!(HomePath, InvalidHomePath, no_display);

/// One INI group, key or value, or a JSON key. A single printable line
/// without the characters that structure an INI file, so writing it can
/// never start a new group or entry.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConfigWord(String);

validated_string!(ConfigWord, InvalidConfigWord);

impl HomePath {
    /// # Errors
    ///
    /// [`InvalidHomePath`] for an empty, overlong or absolute path, one with
    /// a [hidden](toolbox_text::is_hidden) character, or one with an empty,
    /// `.` or `..` component.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidHomePath> {
        let value = value.into();

        SHAPE.check_text(&value)?;

        if value.starts_with('/') {
            return Err(InvalidHomePath::Absolute(value));
        }

        Ok(Self(check_parts(value)?))
    }

    /// A file directly in this folder, as the page lists them.
    ///
    /// # Errors
    ///
    /// [`InvalidHomePath`] when `name` is no single plain component or the
    /// result breaks a rule of the type.
    pub fn join(&self, name: &str) -> Result<Self, InvalidHomePath> {
        if name.contains('/') {
            return Err(InvalidPathShape::InvalidComponent(name.to_owned()).into());
        }

        Self::new(format!("{}/{name}", self.0))
    }
}

impl ConfigWord {
    /// # Errors
    ///
    /// [`InvalidConfigWord`] for an empty or overlong word, one with a
    /// [hidden](toolbox_text::is_hidden) character, `[`, `]`, `=` or `#`, or
    /// blanks around it.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidConfigWord> {
        let value = value.into();

        if value.is_empty() {
            return Err(InvalidConfigWord::Empty);
        }

        if value.len() > MAX_WORD_BYTES {
            return Err(InvalidConfigWord::TooLong {
                max: MAX_WORD_BYTES,
            });
        }

        // A bidi override or a zero-width character would show a word other
        // than the one written to the file.
        if let Some(character) = value
            .chars()
            .find(|character| toolbox_text::is_hidden(*character) || "[]=#".contains(*character))
        {
            return Err(InvalidConfigWord::InvalidCharacter(character));
        }

        if value.trim() != value {
            return Err(InvalidConfigWord::Padded(value));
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

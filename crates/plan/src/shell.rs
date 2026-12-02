//! A login shell the helper may set with `chsh`. The path lands in
//! `/etc/passwd` and in `chsh`'s argv, so it must be a plain absolute path:
//! no field separator, no whitespace, no way to climb out of a folder.

#[cfg(test)]
mod tests;

use crate::component::{InvalidPathShapeError, PathShape, check_parts};
use crate::shown::Shown;

/// `PATH_MAX` is far larger, but no shell lives that deep.
const MAX_SHELL_PATH_BYTES: usize = 255;

/// `:` separates the fields of `/etc/passwd`.
const SHAPE: PathShape = PathShape::new(MAX_SHELL_PATH_BYTES)
    .refusing(|character| character.is_whitespace() || character == ':');

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidShellPathError {
    #[error("the shell path {0}")]
    Shape(InvalidPathShapeError),
    #[error("the shell path `{}` is not absolute", Shown::new(.0))]
    NotAbsolute(String),
}

impl From<InvalidPathShapeError> for InvalidShellPathError {
    fn from(shape: InvalidPathShapeError) -> Self {
        Self::Shape(shape)
    }
}

/// An absolute path such as `/usr/bin/zsh`, printable, without `..`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShellPath(String);

validated_string!(ShellPath, InvalidShellPathError);

impl ShellPath {
    /// # Errors
    ///
    /// [`InvalidShellPathError`] for an empty, overlong or relative path, one
    /// with whitespace, a [hidden](toolbox_text::is_hidden) character or
    /// `:`, or one with an empty, `.` or `..` component.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidShellPathError> {
        let value = value.into();

        SHAPE.check_text(&value)?;

        if !value.starts_with('/') {
            return Err(InvalidShellPathError::NotAbsolute(value));
        }

        Ok(Self(check_parts(value)?))
    }

    pub fn program(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    /// What a list shows for each of `shells`: the program's name, or the
    /// whole path where two paths lead to one name.
    pub fn names(shells: &[Self]) -> Vec<String> {
        shells
            .iter()
            .map(|shell| {
                let program = shell.program();
                let twice = shells
                    .iter()
                    .filter(|other| other.program() == program)
                    .count()
                    > 1;

                if twice { shell.as_str() } else { program }.to_owned()
            })
            .collect()
    }
}

//! A login shell the helper may set with `chsh`. The path lands in
//! `/etc/passwd` and in `chsh`'s argv, so it must be a plain absolute path:
//! no field separator, no whitespace, no way to climb out of a folder.

#[cfg(test)]
mod tests;

use crate::component::{InvalidPathShape, PathShape, check_parts};
use crate::shown::Shown;

/// `PATH_MAX` is far larger, but no shell lives that deep.
const MAX_SHELL_PATH_BYTES: usize = 255;

/// `:` separates the fields of `/etc/passwd`.
const SHAPE: PathShape = PathShape::new(MAX_SHELL_PATH_BYTES)
    .refusing(|character| character.is_whitespace() || character == ':');

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidShellPath {
    #[error("the shell path {0}")]
    Shape(InvalidPathShape),
    #[error("the shell path `{}` is not absolute", Shown::new(.0))]
    NotAbsolute(String),
}

impl From<InvalidPathShape> for InvalidShellPath {
    fn from(shape: InvalidPathShape) -> Self {
        Self::Shape(shape)
    }
}

/// An absolute path such as `/usr/bin/zsh`, printable, without `..`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShellPath(String);

validated_string!(ShellPath, InvalidShellPath);

impl ShellPath {
    /// # Errors
    ///
    /// [`InvalidShellPath`] for an empty, overlong or relative path, one
    /// with whitespace, a [hidden](toolbox_text::is_hidden) character or
    /// `:`, or one with an empty, `.` or `..` component.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidShellPath> {
        let value = value.into();

        SHAPE.check_text(&value)?;

        if !value.starts_with('/') {
            return Err(InvalidShellPath::NotAbsolute(value));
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

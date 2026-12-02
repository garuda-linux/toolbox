//! The name of one file in a folder the Config Files page lists.

#[cfg(test)]
mod tests;

use crate::component::{InvalidPathShape, MAX_NAME_BYTES, PathShape};
use crate::shown::Shown;

const SHAPE: PathShape = PathShape::new(MAX_NAME_BYTES);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidConfigFileName {
    #[error("the file name {0}")]
    Shape(InvalidPathShape),
    #[error("`{}` is not one file name", Shown::new(.0))]
    NotOneComponent(String),
}

impl From<InvalidPathShape> for InvalidConfigFileName {
    fn from(shape: InvalidPathShape) -> Self {
        Self::Shape(shape)
    }
}

/// One component of a path: no `/`, not `.` or `..`, no hidden character
/// and at most `NAME_MAX` bytes. Joined to a folder it names a file
/// directly in it and never climbs out.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConfigFileName(String);

validated_string!(ConfigFileName, InvalidConfigFileName);

impl ConfigFileName {
    /// # Errors
    ///
    /// [`InvalidConfigFileName`] for an empty or overlong name, one with a
    /// hidden character or a `/`, and for `.` and `..`.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidConfigFileName> {
        let value = value.into();

        SHAPE.check_text(&value)?;

        if value.contains('/') || matches!(value.as_str(), "." | "..") {
            return Err(InvalidConfigFileName::NotOneComponent(value));
        }

        Ok(Self(value))
    }
}

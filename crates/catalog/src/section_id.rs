//! The id of a catalog section, which a page's chips pick.

#[cfg(test)]
mod tests;

use std::fmt;

use crate::source::is_valid_id;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is no section id: lowercase words of letters and digits joined by dashes")]
pub struct InvalidSectionId(String);

/// A section of a catalog file, or one a page shows before them, as
/// System Tweaks does. Lowercase words of ASCII letters and digits joined
/// by single dashes, as the catalog files write them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SectionId(String);

impl SectionId {
    /// # Errors
    ///
    /// [`InvalidSectionId`] for a text the catalog files would refuse as
    /// an id.
    pub fn new(id: impl Into<String>) -> Result<Self, InvalidSectionId> {
        let id = id.into();
        if is_valid_id(&id) {
            Ok(Self(id))
        } else {
            Err(InvalidSectionId(id))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

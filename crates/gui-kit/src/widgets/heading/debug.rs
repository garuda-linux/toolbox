//! What a heading shows when printed with `{:?}`. Its controls are closures,
//! so only the texts show.

use std::fmt;

use super::{PageHeader, SectionHeading};

impl fmt::Debug for SectionHeading<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SectionHeading")
            .field("title", &self.title)
            .field("detail", &self.detail)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for PageHeader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PageHeader")
            .field("title", &self.title)
            .field("purpose", &self.purpose)
            .field("trailing_inset", &self.trailing_inset)
            .finish_non_exhaustive()
    }
}

//! What a page header shows when printed with `{:?}`. Its controls are closures,
//! so only the texts show.

use std::fmt;

use super::PageHeader;

impl fmt::Debug for PageHeader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PageHeader")
            .field("title", &self.title)
            .field("purpose", &self.purpose)
            .field("trailing_inset", &self.trailing_inset)
            .finish_non_exhaustive()
    }
}

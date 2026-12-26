use std::path::Path;

use toolbox_plan::EditCopy;
use toolbox_system::EditFolder;

/// The private copy of a file under edit, removed however the edit ends,
/// a panic included, and a signal at the editor, as `review` counts it.
/// [`Self::keep`] leaves it in place.
pub(super) struct Removed<'edit> {
    copies: &'edit EditFolder,
    copy: EditCopy,
    kept: bool,
}

impl<'edit> Removed<'edit> {
    pub(super) const fn new(copies: &'edit EditFolder, copy: EditCopy) -> Self {
        Self {
            copies,
            copy,
            kept: false,
        }
    }

    pub(super) const fn copies(&self) -> &EditFolder {
        self.copies
    }

    pub(super) const fn copy(&self) -> &EditCopy {
        &self.copy
    }

    /// `false` only when the copy is known to be gone. In a folder that
    /// cannot be entered it may still hold the edit.
    pub(super) fn may_exist(&self) -> bool {
        !matches!(Path::new(self.copy.as_str()).try_exists(), Ok(false))
    }

    /// Leaves the copy in place and says how long it stays.
    pub(super) fn keep(&mut self) -> &'static str {
        self.kept = true;

        match self.copies.keep(&self.copy) {
            Ok(()) => "until you log out",
            Err(error) => {
                tracing::warn!("the kept copy goes with the next edit: {error}");

                "until the next edit or start of the window removes it"
            }
        }
    }
}

impl Drop for Removed<'_> {
    fn drop(&mut self) {
        if self.kept {
            return;
        }

        if let Err(error) = self.copies.remove(&self.copy) {
            tracing::warn!(
                "the private copy {} could not be removed: {error}",
                self.copy.as_str()
            );
        }
    }
}

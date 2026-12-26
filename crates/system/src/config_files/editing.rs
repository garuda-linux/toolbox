//! How the editor of a config file edit plays its part. The system
//! starts the editor the user picked. A dry run starts no program at all,
//! so its stand-in needs none installed and makes the change itself.

#[cfg(test)]
mod tests;

use toolbox_plan::protocol::RealRun;
use toolbox_plan::{EditCopy, Editor};

use super::{EditFolder, EditFolderError};

pub trait Editing: Send + Sync {
    /// The editor to start, given the one `$VISUAL` or `$EDITOR` picked
    /// among the installed ones. `None` refuses the edit.
    fn editor(&self, chosen: Option<Editor>) -> Option<Editor>;

    /// Runs once the editor step ended, before the copy is read back.
    ///
    /// # Errors
    ///
    /// When the copy cannot be written.
    fn after_edit(&self, copies: &EditFolder, copy: &EditCopy) -> Result<(), EditFolderError>;
}

#[derive(Debug)]
pub struct SystemEditor(());

impl SystemEditor {
    pub const fn new(_real: RealRun) -> Self {
        Self(())
    }
}

impl Editing for SystemEditor {
    fn editor(&self, chosen: Option<Editor>) -> Option<Editor> {
        chosen
    }

    fn after_edit(&self, _copies: &EditFolder, _copy: &EditCopy) -> Result<(), EditFolderError> {
        Ok(())
    }
}

/// Runs no editor. `stand_in_edit` takes the edit's place.
#[derive(Debug)]
pub struct DryRunEditor;

impl Editing for DryRunEditor {
    fn editor(&self, chosen: Option<Editor>) -> Option<Editor> {
        chosen.or(Some(Editor::Micro))
    }

    fn after_edit(&self, copies: &EditFolder, copy: &EditCopy) -> Result<(), EditFolderError> {
        copies.stand_in_edit(copy)
    }
}

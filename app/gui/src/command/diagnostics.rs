//! A click on the Diagnostics page.

use std::sync::Arc;

use toolbox_state::diagnostics::{Redacted, Selection};

use super::{AppCommand, Command};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiagnosticsCommand {
    /// Starts a collection of the selected parts.
    Collect(Selection),
    Cancel,
    /// Uploads the report the question showed, once the user agreed.
    Upload(Arc<Redacted>),
    /// Hides the last upload's link or failure.
    HideShare,
}

impl From<DiagnosticsCommand> for Command {
    fn from(command: DiagnosticsCommand) -> Self {
        Self::App(AppCommand::Diagnostics(command))
    }
}

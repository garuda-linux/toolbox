//! The hooks of the Diagnostics service, which lives in `toolbox-services`
//! and so gets its [`PageService`] impl here.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use toolbox_core::ChangeSet;
use toolbox_services::diagnostics::page::Changed;
use toolbox_state::Snapshot;

use super::{Answer, Copied, Handled, PageService, answers};
use crate::command::{AppCommand, DiagnosticsCommand};
use crate::diagnostics::Diagnostics;
use crate::page::PageId;

impl PageService for Diagnostics {
    fn handle(
        &mut self,
        command: &AppCommand,
        _changes: &ChangeSet,
        _snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::Diagnostics(command) = command else {
            return Handled::Passed;
        };

        match command {
            DiagnosticsCommand::Collect(selection) => self.collect(*selection),
            DiagnosticsCommand::Cancel => self.cancel(),
            DiagnosticsCommand::Upload(text) => self.upload(Arc::clone(text)),
            DiagnosticsCommand::HideShare => self.clear_upload(),
        }

        Handled::taken()
    }

    /// A finished report or upload, for the clipboard.
    fn take(&mut self, _page: PageId, _snapshot: &Snapshot) -> Vec<AppCommand> {
        let changes = Self::take(self);
        let copies = changes.into_iter().filter_map(|changed| match changed {
            Changed::Report { ready: true } => Some(Answer::Copy {
                text: Copied(self.page().report.clone()),
                toast: "diagnostics-report-copied",
            }),
            Changed::Upload { done: true } => self.page().share.paste().map(|paste| Answer::Copy {
                text: Copied(paste.link.to_string()),
                toast: "share-link-copied",
            }),
            Changed::Status
            | Changed::Report { ready: false }
            | Changed::Upload { done: false } => None,
        });

        answers(copies)
    }
}

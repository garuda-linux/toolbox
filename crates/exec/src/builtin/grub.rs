//! `/etc/default/grub`. The edit is computed in `toolbox-plan` and written
//! through the `secure` module: only the wanted variables change, the write
//! is atomic, and a symlink planted on the way leads nowhere.

#[cfg(test)]
mod tests;

use std::io;
use std::path::Path;

use toolbox_plan::protocol::Outcome;
use toolbox_plan::{
    GRUB_DEFAULTS, GRUB_DEFAULTS_BACKUP, GrubSettings, ParametersChangeError, ReplacedValue, StepId,
};

use super::FileChange;
use crate::apply::EventSink;
use crate::report::output;
use crate::secure;

/// What the edit did, and the values it wrote over.
#[derive(Debug, PartialEq, Eq)]
struct GrubEdit {
    change: FileChange,
    replaced: Vec<ReplacedValue>,
}

#[derive(Debug, thiserror::Error)]
pub enum GrubError {
    #[error("the file does not exist, so GRUB is not the boot loader of this system")]
    Missing,
    #[error(transparent)]
    Parameters(#[from] ParametersChangeError),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Edits the file and names every value it replaces, as one of them may
/// have been set by someone else since the change was queued.
pub fn execute(
    root: &Path,
    step: StepId,
    settings: &GrubSettings,
    sink: &mut dyn EventSink,
) -> Outcome {
    let edited = edit_grub_defaults(root, settings).map(|edit| {
        for value in &edit.replaced {
            output(step, sink, &format!("{value}\n"));
        }

        edit.change
    });

    super::changed(step, sink, &format!("/{GRUB_DEFAULTS}"), edited)
}

/// Sets `settings` in `/etc/default/grub` below `root` and keeps the
/// file as it was as `grub.bak` beside it.
///
/// # Errors
///
/// When the file is missing (GRUB is not the boot loader, and the helper
/// never creates the file), a folder on the way is a symlink, the file is
/// a symlink or not UTF-8, the write fails, or its command line does not
/// take the change.
fn edit_grub_defaults(root: &Path, settings: &GrubSettings) -> Result<GrubEdit, GrubError> {
    let (dir, name) = secure::open_parent(root, GRUB_DEFAULTS)?;
    let Some(current) = secure::read_text(&dir, name)? else {
        return Err(GrubError::Missing);
    };

    let wanted = settings.apply(&current)?;

    let change = super::rewritten(&dir, name, &current, &wanted, Some(GRUB_DEFAULTS_BACKUP))?;

    Ok(GrubEdit {
        change,
        replaced: settings.replaced(&current),
    })
}

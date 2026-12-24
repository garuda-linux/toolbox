#[cfg(test)]
mod tests;

use std::io;
use std::path::Path;

use toolbox_plan::sdboot::KERNEL_CMDLINE;
use toolbox_plan::{KernelParameters, ParametersChange, ParametersChangeError};

use super::FileChange;
use crate::secure;

const BACKUP: &str = "cmdline.bak";

/// What kernel-install builds in while [`KERNEL_CMDLINE`] is missing, and
/// what the page then shows.
const RUNNING: &str = "proc/cmdline";

#[derive(Debug, thiserror::Error)]
pub enum CmdlineError {
    #[error(transparent)]
    Parameters(#[from] ParametersChangeError),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// # Errors
///
/// When a folder on the way or the file is a symlink, the file is not
/// UTF-8, the write fails, or the line does not take the change.
pub fn write_kernel_cmdline(
    root: &Path,
    parameters: &ParametersChange,
) -> Result<FileChange, CmdlineError> {
    let (dir, name) = secure::open_parent(root, KERNEL_CMDLINE)?;
    let current = secure::read_text(&dir, name)?;

    let now = match &current {
        Some(text) => KernelParameters::parse(text),
        None => KernelParameters::parse(&std::fs::read_to_string(root.join(RUNNING))?),
    };

    let wanted = parameters.on(now.as_ref())?;

    super::rewritten(
        &dir,
        name,
        current.as_deref().unwrap_or_default(),
        &format!("{wanted}\n"),
        current.is_some().then_some(BACKUP),
    )
    .map_err(Into::into)
}

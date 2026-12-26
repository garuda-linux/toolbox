#[cfg(test)]
mod tests;

use std::path::Path;

use toolbox_plan::sdboot::LoaderChange;

use super::{FileChange, rewritten_with};
use crate::sdboot::SdBootError;
use crate::secure;

const BACKUP: &str = "loader.conf.bak";

/// # Errors
///
/// When no ESP is mounted, a folder on the way is a symlink, the file is
/// a symlink or not UTF-8, or the write fails.
pub(super) fn edit_loader_conf(
    root: &Path,
    change: &LoaderChange,
) -> Result<FileChange, SdBootError> {
    let path = crate::sdboot::esp(root)?.loader_conf();

    let (dir, name) = secure::open_parent(root, path)?;
    let current = secure::read_text(dir, name)?;
    let wanted = change.apply(current.text().unwrap_or_default());

    Ok(rewritten_with(current, &wanted, |current| {
        current
            .replace_on_esp(&wanted, BACKUP)
            .map(|()| FileChange::Written)
    })?)
}

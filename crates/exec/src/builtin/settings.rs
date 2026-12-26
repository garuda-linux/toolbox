//! The files behind the System Tweaks page: `/etc/shells` (read only),
//! NetworkManager's drop-ins and garuda-update's config. Every write goes
//! through the `secure` module, so a symlink planted in one of these
//! folders leads nowhere.

#[cfg(test)]
mod tests;

use std::io;
use std::path::Path;

use toolbox_plan::procedure::SHELLS;
use toolbox_plan::{
    DNS_CONFIG, DnsProvider, GARUDA_UPDATE_CONFIG, GarudaUpdateFlag, NETWORKMANAGER_CONF_D,
    OLD_WIFI_BACKEND_CONFIG, ShellPath, Toggle, WIFI_BACKEND_CONFIG, WifiBackend,
};

use super::{FileChange, saved};
use crate::secure;

/// # Errors
///
/// When the list cannot be read.
pub fn shell_is_listed(root: &Path, shell: &ShellPath) -> io::Result<bool> {
    let list = toolbox_plan::lines::lossy(std::fs::read(root.join(SHELLS))?);

    Ok(toolbox_plan::lines::entries(&list).any(|line| line == shell.as_str()))
}

/// The folder must exist: without it NetworkManager is not installed and
/// the file would do nothing.
///
/// # Errors
///
/// When the folder is missing or reached through a symlink, or the write
/// or removal fails.
pub fn write_dns_config(root: &Path, provider: DnsProvider) -> io::Result<FileChange> {
    let dir = secure::open_dir(root, Path::new(NETWORKMANAGER_CONF_D))?;

    saved(provider.config().map_or_else(
        || secure::remove_unread(&dir, &[DNS_CONFIG]).map(removed),
        |content| {
            secure::replace_unread(&dir, DNS_CONFIG, content.as_bytes(), None)
                .map(|_| FileChange::Written)
        },
    ))
}

/// # Errors
///
/// When the folder is missing or reached through a symlink, or the write
/// or removal fails.
pub fn write_wifi_backend(root: &Path, backend: WifiBackend) -> io::Result<FileChange> {
    let dir = secure::open_dir(root, Path::new(NETWORKMANAGER_CONF_D))?;

    if let Some(content) = backend.config() {
        return saved(
            secure::replace_unread(&dir, WIFI_BACKEND_CONFIG, content.as_bytes(), None)
                .map(|_| FileChange::Written),
        );
    }

    // The Console names the last one, which a failure then leaves as it was.
    let files = [OLD_WIFI_BACKEND_CONFIG, WIFI_BACKEND_CONFIG];

    saved(secure::remove_unread(&dir, &files).map(removed))
}

/// Creates the folder and the file when they are missing.
///
/// # Errors
///
/// When a folder on the way is a symlink, the file is not UTF-8, or the
/// write fails.
pub fn set_garuda_update_flag(
    root: &Path,
    flag: GarudaUpdateFlag,
    wish: Toggle,
) -> io::Result<FileChange> {
    let (folder, name) = secure::split(GARUDA_UPDATE_CONFIG)?;
    let dir = secure::create_dirs(root, folder)?;
    let current = secure::read_text(dir, name)?;
    let wanted = flag.set(current.text().unwrap_or_default(), wish);

    super::rewritten(current, &wanted, None)
}

const fn removed(any: bool) -> FileChange {
    if any {
        FileChange::Removed
    } else {
        FileChange::Unchanged
    }
}

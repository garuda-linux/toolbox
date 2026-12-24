//! The GRUB menu, kept in the user's cache folder after each read of it.
//! `grub.cfg` is root's alone on Garuda, and tab completion and `queue
//! show` never ask the helper, so they take the entries from here.

#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustix::process::Uid;
use toolbox_config::Paths;
use toolbox_core::features::boot::view::{BootEntryId, entries};
use toolbox_fs::{Mode, Permissions, Replace};
use toolbox_plan::{GrubMenu, MenuEntryId};
use toolbox_system::{BootMenuSource, MenuRead};

/// Far above the entries of a real menu, which `GrubMenu` caps at a thousand.
const MAX_BYTES: usize = 512 * 1024;

const FILE_NAME: &str = "boot-entries";

/// A [`BootMenuSource`] that keeps each GRUB menu it reads.
#[derive(Debug)]
pub struct Keeping<S> {
    menu: S,
    file: Option<PathBuf>,
}

impl<S> Keeping<S> {
    /// Keeps it in [`file`].
    pub fn new(menu: S) -> Self {
        Self::at(menu, file())
    }

    const fn at(menu: S, file: Option<PathBuf>) -> Self {
        Self { menu, file }
    }
}

impl<S> BootMenuSource for Keeping<S>
where
    S: BootMenuSource,
{
    fn menu(&self, cancel: &Arc<AtomicBool>) -> MenuRead {
        let read = self.menu.menu(cancel);
        if let (MenuRead::Known(menu), Some(file)) = (&read, &self.file) {
            keep(file, menu);
        }

        read
    }
}

/// The ids `boot set default` takes, the submenus left out.
pub fn ids(menu: &GrubMenu) -> Vec<MenuEntryId> {
    entries(Some(menu))
        .into_iter()
        .filter_map(|row| match row.entry {
            BootEntryId::Grub(id) => Some(id),
            BootEntryId::SdBoot(_) => None,
        })
        .collect()
}

/// The file in the user's cache folder, `None` without one or as root.
pub fn file() -> Option<PathBuf> {
    file_of(&Paths::from_process(), rustix::process::geteuid())
}

/// Root would leave a file the user cannot replace in a home it has no
/// business writing to.
fn file_of(paths: &Paths, user: Uid) -> Option<PathBuf> {
    if user.is_root() {
        return None;
    }

    paths.cache_dir().map(|cache| cache.join(FILE_NAME))
}

/// Replaced whole, so a Tab meanwhile reads the old menu or the new one.
/// A file that cannot be written leaves the old one.
pub fn keep(path: &Path, menu: &GrubMenu) {
    let text = match serde_json::to_vec(menu) {
        Ok(text) => text,
        Err(error) => {
            tracing::debug!("cannot write the boot entries down: {error}");
            return;
        }
    };

    let private = Replace::new(Permissions::Exactly(Mode::RUSR.union(Mode::WUSR)));

    if let Err(error) = toolbox_fs::replace(path, &text, &private) {
        tracing::debug!(
            "cannot keep the boot entries in {}: {error}",
            path.display()
        );
    }
}

/// The kept menu, each id checked, as the user may have edited the file.
/// `None` for a file that is missing, no menu or too large.
pub fn read(path: &Path) -> Option<GrubMenu> {
    let text = File::open(path)
        .and_then(|file| toolbox_fs::read_capped::<Vec<u8>>(file, MAX_BYTES))
        .ok()
        .flatten()
        .and_then(|bytes| String::from_utf8(bytes).ok())?;

    GrubMenu::parse(&text).ok()
}

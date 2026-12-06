//! The boot menu's entry ids, kept in the user's cache folder after each
//! read of the menu. `grub.cfg` is root's alone on Garuda, and tab
//! completion never asks the helper, so it offers these instead.

#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustix::process::Uid;
use toolbox_config::Paths;
use toolbox_core::features::boot::view::entries;
use toolbox_fs::{Mode, Permissions, Replace};
use toolbox_plan::{GrubMenu, MenuEntryId};
use toolbox_system::{BootMenuSource, MenuRead};

/// Far above the ids of a real menu, which `GrubMenu` caps at a thousand.
const MAX_BYTES: usize = 512 * 1024;

const FILE_NAME: &str = "boot-entries";

/// A [`BootMenuSource`] that keeps the ids of each GRUB menu it reads.
#[derive(Debug)]
pub struct Keeping<S> {
    menu: S,
    file: Option<PathBuf>,
}

impl<S> Keeping<S> {
    /// Keeps them in [`file`].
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
            keep(file, &ids(menu));
        }

        read
    }
}

/// The ids `boot set default` takes, the submenus left out.
pub fn ids(menu: &GrubMenu) -> Vec<String> {
    entries(Some(menu))
        .into_iter()
        .map(|row| row.entry.as_str().to_owned())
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

/// Replaced whole, so a Tab meanwhile reads the old ids or the new ones.
/// A file that cannot be written leaves the old one.
pub fn keep(path: &Path, ids: &[String]) {
    let mut text = String::new();
    for id in ids {
        text.push_str(id);
        text.push('\n');
    }

    let private = Replace::new(Permissions::Exactly(Mode::RUSR.union(Mode::WUSR)));
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| toolbox_fs::replace(path, text.as_bytes(), &private));

    if let Err(error) = written {
        tracing::debug!(
            "cannot keep the boot entries in {}: {error}",
            path.display()
        );
    }
}

/// The kept ids, each checked as a menu entry id, as the user may have
/// edited the file. None for a file that is missing, unreadable or too
/// large.
pub fn read(path: &Path) -> Vec<String> {
    let text = File::open(path)
        .and_then(|file| toolbox_fs::read_capped::<Vec<u8>>(file, MAX_BYTES))
        .ok()
        .flatten()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default();

    text.lines()
        .filter_map(|line| MenuEntryId::new(line).ok())
        .map(|id| id.as_str().to_owned())
        .collect()
}

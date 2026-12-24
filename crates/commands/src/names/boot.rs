//! The names of the kernels, the boot menu's entries and the kernel
//! parameters.

use std::io;
use std::path::Path;

use toolbox_core::ChangeSet;
use toolbox_core::features::boot::shown;
use toolbox_core::features::kernels::view::BootMenus;
use toolbox_plan::{GRUB_CONFIG, GrubMenu, GrubPlatform, MenuEntryId};
use toolbox_services::boot_menu::kept;
use toolbox_state::Snapshot;
use toolbox_system::Libalpm;

use super::with;
use crate::lists::{self, KernelRow};

pub fn kernels() -> Snapshot {
    with(Libalpm::system().linux_packages())
}

pub fn kernel_names(snapshot: &Snapshot) -> Vec<String> {
    kernel_rows(snapshot, |_| true)
}

pub fn installed_kernel_names(snapshot: &Snapshot) -> Vec<String> {
    kernel_rows(snapshot, |row| row.installed)
}

fn kernel_rows(snapshot: &Snapshot, keep: impl Fn(&KernelRow) -> bool) -> Vec<String> {
    lists::kernels(snapshot, BootMenus::default())
        .unwrap_or_default()
        .into_iter()
        .filter(keep)
        .map(|row| row.name.as_str().to_owned())
        .collect()
}

pub fn entry_ids(config: &str, platform: GrubPlatform) -> Vec<String> {
    names(kept::ids(&GrubMenu::for_platform(config, platform)))
}

pub fn boot_entry_names() -> Vec<String> {
    let root = Path::new("/");

    boot_entries(
        std::fs::read_to_string(root.join(GRUB_CONFIG)),
        toolbox_system::grub_platform(root),
        kept::file().as_deref(),
    )
}

/// The entries of `grub.cfg`, else those the last read of the menu kept
/// when the user may not read it.
pub fn boot_entries(
    config: io::Result<String>,
    platform: GrubPlatform,
    kept: Option<&Path>,
) -> Vec<String> {
    match config {
        Ok(config) => entry_ids(&config, platform),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => kept
            .and_then(kept::read)
            .map(|menu| names(kept::ids(&menu)))
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn names(ids: impl IntoIterator<Item = MenuEntryId>) -> Vec<String> {
    ids.into_iter().map(|id| id.as_str().to_owned()).collect()
}

pub fn parameter_names(snapshot: &Snapshot) -> Vec<String> {
    shown(snapshot, &ChangeSet::default())
        .and_then(|now| now.parameters)
        .map(|parameters| parameters.iter().map(ToString::to_string).collect())
        .unwrap_or_default()
}

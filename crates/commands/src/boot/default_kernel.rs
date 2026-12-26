//! `kernels default` on a system that GRUB starts.

use toolbox_core::ChangeSet;
use toolbox_core::features::boot::edit::Edit;
use toolbox_plan::{GrubMenu, MenuEntry, PackageName};
use toolbox_state::Snapshot;

use super::{MENU_UNREAD, edit_onto, unknown_kernel};
use crate::change::Refused;
use crate::notes::{Queued, fresh};

/// The default entry set to `kernel`'s entry in `menu`.
///
/// # Errors
///
/// [`Refused`] for a kernel the menu has no entry of.
pub fn default_kernel(
    kernel: &PackageName,
    menu: &GrubMenu,
    snapshot: &Snapshot,
) -> Result<Queued, Refused> {
    let entry = kernel_entry(kernel, menu, snapshot)?;

    // The id holds the disk's UUID. The menu shows the entry's title.
    fresh(
        || format!("`{}` is the default entry already", entry.title.as_str()),
        |changes| default_onto(entry, snapshot, changes),
    )
}

/// [`default_kernel`] onto `changes`.
///
/// # Errors
///
/// As [`default_kernel`], or [`Refused::Unavailable`] without a `menu`.
pub fn default_kernel_onto(
    kernel: &PackageName,
    menu: Option<GrubMenu>,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let menu = menu.ok_or_else(|| Refused::unread(MENU_UNREAD))?;
    default_onto(kernel_entry(kernel, &menu, snapshot)?, snapshot, changes)
}

fn kernel_entry<'a>(
    kernel: &PackageName,
    menu: &'a GrubMenu,
    snapshot: &Snapshot,
) -> Result<&'a MenuEntry, Refused> {
    menu.kernel_entry(kernel).ok_or_else(|| {
        let text = format!("the boot menu has no entry of `{kernel}`, see `boot entries`");
        unknown_kernel(text, kernel, snapshot)
    })
}

fn default_onto(
    entry: &MenuEntry,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    edit_onto(
        Edit::Default(entry.id.as_str().to_owned()),
        snapshot,
        changes,
    )
}

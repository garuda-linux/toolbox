//! The queued default entry and the kernel it leaves the menu with: a
//! queue that holds both a kernel's entry as the default and the removal
//! of that kernel would name an entry that is gone.

use toolbox_plan::{DefaultEntry, GrubKey, GrubSetting, MenuEntryId, PackageName};

use super::{Refusal, set};
use crate::domains::{GrubDefaults, Packages};
use crate::{ChangeSet, Snapshot};

/// Makes `entry` the one GRUB starts by default.
///
/// # Errors
///
/// [`Refusal::Unavailable`] without `/etc/default/grub`, and
/// [`Refusal::KernelLeaving`].
pub fn set_default(
    entry: MenuEntryId,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let leaving = changes
        .queued_iter::<Packages>()
        .any(|(package, wish)| !wish.is_on() && entry.goes_with(package));

    if leaving {
        return Err(Refusal::KernelLeaving);
    }

    set(
        GrubSetting::Default(DefaultEntry::Entry(entry)),
        changes,
        snapshot,
    )
}

/// Whether an entry that goes with `kernel` waits to become the default.
pub fn default_queued(kernel: &PackageName, changes: &ChangeSet) -> bool {
    matches!(
        GrubDefaults::queued(changes, GrubKey::Default),
        Some(GrubSetting::Default(DefaultEntry::Entry(entry))) if entry.goes_with(kernel)
    )
}

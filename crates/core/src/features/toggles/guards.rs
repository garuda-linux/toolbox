//! The other pages' rules a switch meets: a removal meets the package
//! rules, a group change the Users page.

use toolbox_catalog::{Check, ToggleEntry};
use toolbox_plan::Toggle;

use super::{Refusal, Subject, membership, removed_package};
use crate::features::packages::queue::{self, Refusal as PackageRefusal};
use crate::features::{Refused, kernels, users};
use crate::{ChangeSet, Snapshot};

/// The rules every removal meets, for the package the switch takes away
/// and the entry's `also` packages. Those count as removed even when another
/// entry keeps one, which can refuse more than pacman would, never less.
pub(super) fn removal_allowed(
    entry: &ToggleEntry,
    wish: Toggle,
    snapshot: &Snapshot,
    changes: &ChangeSet,
) -> Result<(), Refused<Refusal, Subject>> {
    let Check::Package(name) = entry.check() else {
        return Ok(());
    };

    if wish.is_on() {
        return Ok(());
    }

    let removed: Vec<_> = core::iter::once(removed_package(name, snapshot))
        .chain(entry.also().iter().cloned())
        .collect();

    queue::may_remove_all(&removed, changes, snapshot).map_err(|refused| {
        let refusal = match refused.refusal {
            PackageRefusal::Protected(why) => Refusal::Protected(why),
            PackageRefusal::TakesAlong(why) => Refusal::TakesAlong(why),
            PackageRefusal::RunningKernel => Refusal::Kernel(kernels::Refusal::Running),
            PackageRefusal::RunningUnknown => Refusal::Kernel(kernels::Refusal::RunningUnknown),
            PackageRefusal::LastKernel => Refusal::Kernel(kernels::Refusal::LastKernel),
            PackageRefusal::DefaultQueued => Refusal::Kernel(kernels::Refusal::DefaultQueued),
            kept @ (PackageRefusal::Unread
            | PackageRefusal::NotOffered
            | PackageRefusal::Conflicts
            | PackageRefusal::NeedsConflicting
            | PackageRefusal::ConflictsQueued
            | PackageRefusal::Twice
            | PackageRefusal::NeedsLeaving
            | PackageRefusal::NeededBy
            | PackageRefusal::ServiceQueued
            | PackageRefusal::OwnerLeaving
            | PackageRefusal::MakesRoom) => Refusal::Package(kept),
        };

        Refused::new(refusal, refused.subject)
    })
}

/// The Users page's guards for the membership a group entry changes.
pub(super) fn account_allowed(
    entry: &ToggleEntry,
    wish: Toggle,
    snapshot: &Snapshot,
    changes: &ChangeSet,
) -> Result<(), Refused<Refusal, Subject>> {
    let Check::Group(group) = entry.check() else {
        return Ok(());
    };

    let Some(membership) = membership(group, snapshot) else {
        return Err(Refusal::Account(users::Refusal::Unavailable).of_entry(entry.id()));
    };

    users::membership_allowed(&membership, wish, changes, snapshot)
        .map_err(|refusal| Refusal::of_membership(refusal, &membership))
}

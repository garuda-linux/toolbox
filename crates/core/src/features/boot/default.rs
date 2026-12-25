//! The queued default entry and the kernel it leaves the menu with: a
//! queue that holds both a kernel's entry as the default and the removal
//! of that kernel would name an entry that is gone. GRUB and systemd-boot
//! share the rule.

use std::collections::BTreeSet;

use toolbox_plan::sdboot::{LoaderKey, LoaderSetting};
use toolbox_plan::{
    DefaultEntry, GrubKey, GrubSetting, LoaderDefault, MenuEntryId, PackageName, Toggle,
};
use toolbox_state::boot::CurrentLoader;
use toolbox_state::kernels::KernelReleases;

use super::{Refusal, set};
use crate::domains::{GrubDefaults, LoaderSettingsDomain, Packages};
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

/// Whether the entry `default` names leaves systemd-boot's menu with the
/// queued removals.
pub fn loader_leaves(default: &LoaderDefault, changes: &ChangeSet, snapshot: &Snapshot) -> bool {
    let named = named_by(default, snapshot);

    !named.is_empty() && named.iter().all(|kernel| leaves(kernel, changes))
}

/// Whether an entry that goes with `kernel` waits to become the default.
pub fn default_queued(kernel: &PackageName, changes: &ChangeSet, snapshot: &Snapshot) -> bool {
    let on_grub = matches!(
        GrubDefaults::queued(changes, GrubKey::Default),
        Some(GrubSetting::Default(DefaultEntry::Entry(entry))) if entry.goes_with(kernel)
    );

    if on_grub {
        return true;
    }

    let Some(default) = loader_default(changes) else {
        return false;
    };

    let named = named_by(&default, snapshot);
    named.contains(&kernel)
        && named
            .iter()
            .all(|named| *named == kernel || leaves(named, changes))
}

/// The kernels queued to go beside a default entry of systemd-boot whose
/// name tells no kernel.
///
/// Only [`CurrentLoader`] tells then whether one of them is the entry's.
pub fn leaving_beside_default<'snapshot>(
    changes: &ChangeSet,
    snapshot: &'snapshot Snapshot,
) -> BTreeSet<&'snapshot PackageName> {
    let untold = loader_default(changes)
        .is_some_and(|default| !default.is_saved() && named_by(&default, snapshot).is_empty());

    snapshot
        .part::<KernelReleases>()
        .filter(|_| untold)
        .into_iter()
        .flat_map(|releases| releases.0.keys())
        .filter(|kernel| leaves(kernel, changes))
        .collect()
}

fn loader_default(changes: &ChangeSet) -> Option<LoaderDefault> {
    match LoaderSettingsDomain::queued(changes, LoaderKey::Default) {
        Some(LoaderSetting::Default(default)) => default,
        _ => None,
    }
}

fn leaves(kernel: &PackageName, changes: &ChangeSet) -> bool {
    changes.wish::<Packages>(kernel) == Some(&Toggle::Off)
}

/// The installed kernels whose entry `default` names: by the release its
/// image holds, or by its name alone for a pattern and an unread menu. A
/// pattern may fit more than one, then it names an entry until the last of
/// them is gone.
fn named_by<'snapshot>(
    default: &LoaderDefault,
    snapshot: &'snapshot Snapshot,
) -> Vec<&'snapshot PackageName> {
    let held = snapshot
        .part::<CurrentLoader>()
        .into_iter()
        .flat_map(|loader| &loader.releases)
        .find(|(id, _)| id.as_str() == default.as_str())
        .map(|(_, release)| release);

    snapshot
        .part::<KernelReleases>()
        .into_iter()
        .flat_map(|releases| &releases.0)
        .filter(|(_, release)| {
            held.map_or_else(|| default.goes_with(release), |held| held == *release)
        })
        .map(|(kernel, _)| kernel)
        .collect()
}

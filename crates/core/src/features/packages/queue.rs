//! A click on Install or Remove, queued in the packages domain like
//! Discover's apps.

#[cfg(test)]
mod tests;

use toolbox_plan::{PackageName, Protection, Toggle};
use toolbox_state::Part;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::protected::CascadeRefusal;
use super::{clash, protected};
use crate::domains::{AurPackages, Packages};
use crate::features::toggles::Subject;
use crate::features::{Refused, kernels};
use crate::{ChangeSet, Snapshot};

/// The default is what `strum::EnumIter` puts into the `Package` variant
/// of the kernel and locale refusals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, strum::IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Refusal {
    /// No configured repository has the package.
    NotOffered,
    /// A part of the snapshot the check needs is not read yet.
    #[default]
    Unread,
    /// The kernel runs right now.
    RunningKernel,
    /// Which kernel runs is not known, so no kernel may go.
    RunningUnknown,
    /// The last installed kernel, without which the system does not boot.
    LastKernel,
    /// The kernel's own boot entry waits to become the default.
    DefaultQueued,
    /// `toolbox_plan::protection` keeps the package, for this reason.
    Protected(Protection),
    /// The removal would take a protected dependency along, the
    /// [`Refused::subject`].
    TakesAlong(Protection),
    /// The package conflicts with the installed package that is the
    /// [`Refused::subject`], which pacman would not replace.
    Conflicts,
    /// The package needs the first of the [`Refused::subject`]'s pair, which
    /// conflicts with the second, an installed one that stays.
    NeedsConflicting,
    /// The package conflicts with the [`Refused::subject`], which waits to
    /// be installed.
    ConflictsQueued,
    /// The package waits already, from the other of the AUR and the
    /// repositories.
    Twice,
    /// The package needs the [`Refused::subject`], which waits for its
    /// removal. pacman would install it again.
    NeedsLeaving,
    /// The queued package that is the [`Refused::subject`] needs the package,
    /// so its removal would not last.
    NeededBy,
    /// The queue starts the unit that is the [`Refused::subject`] at boot,
    /// which goes with the package.
    ServiceQueued,
    /// The unit comes from the [`Refused::subject`], which waits for its
    /// removal.
    OwnerLeaving,
    /// The queued removal makes room for the queued package that is the
    /// [`Refused::subject`], so it is not taken back alone.
    MakesRoom,
}

impl From<kernels::Refusal> for Refusal {
    fn from(refusal: kernels::Refusal) -> Self {
        match refusal {
            kernels::Refusal::Running => Self::RunningKernel,
            kernels::Refusal::RunningUnknown => Self::RunningUnknown,
            kernels::Refusal::LastKernel => Self::LastKernel,
            kernels::Refusal::DefaultQueued => Self::DefaultQueued,
            kernels::Refusal::Package(refusal) => refusal,
        }
    }
}

impl Refusal {
    pub fn of(self, package: &PackageName) -> Refused<Self, Subject> {
        Refused::new(self, Subject::Package(package.clone()))
    }
}

/// The part `P` of `snapshot`, or [`Refusal::Unread`] of `package` while
/// no probe delivered it.
pub(super) fn part_for<'snapshot, P>(
    snapshot: &'snapshot Snapshot,
    package: &PackageName,
) -> Result<&'snapshot P, Refused<Refusal, Subject>>
where
    P: Part,
{
    snapshot
        .part::<P>()
        .ok_or_else(|| Refusal::Unread.of(package))
}

/// A dependency it would take along is what the text names.
fn cascade(refusal: CascadeRefusal, package: &PackageName) -> Refused<Refusal, Subject> {
    match refusal {
        CascadeRefusal::Unread => Refusal::Unread.of(package),
        CascadeRefusal::TakesAlong(why, along) => {
            Refused::new(Refusal::TakesAlong(why), Subject::Package(along))
        }
    }
}

/// Whether a queued package may bring a unit, a group or the like that
/// another queued change needs.
pub(crate) fn brings_packages(changes: &ChangeSet) -> bool {
    changes.queued_iter::<AurPackages>().next().is_some()
        || changes
            .queued_iter::<Packages>()
            .any(|(_, wish)| wish.is_on())
}

/// The queued removals of the packages domain, sorted by name.
pub(super) fn queued_removals(changes: &ChangeSet) -> Vec<PackageName> {
    changes
        .queued_iter::<Packages>()
        .filter(|(_, wish)| !wish.is_on())
        .map(|(package, _)| package.clone())
        .collect()
}

/// The removals queued in the packages domain plus `adding`: the targets
/// of the next apply's one `pacman -Rns`.
fn removal_batch(changes: &ChangeSet, adding: &[PackageName]) -> Vec<PackageName> {
    let mut batch = queued_removals(changes);
    batch.extend(adding.iter().cloned());
    batch
}

/// The protected list, what the batch takes along and the Kernels page's
/// rules, which every removal of an installed package meets.
///
/// # Errors
///
/// [`Refusal::Protected`], [`Refusal::TakesAlong`], [`Refusal::Unread`]
/// without the dependency graph, or a kernel refusal.
pub(crate) fn may_remove(
    package: &PackageName,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refused<Refusal, Subject>> {
    may_remove_all(core::slice::from_ref(package), changes, snapshot)
}

/// [`may_remove`] for packages that go together. Every page and command that
/// queues a removal in the packages domain asks this first, except the Kernels
/// page, see [`protection_allows`].
///
/// # Errors
///
/// As [`may_remove`], naming the first package that is refused.
pub(crate) fn may_remove_all(
    packages: &[PackageName],
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refused<Refusal, Subject>> {
    protection_allows(packages, changes, snapshot)?;

    for package in packages {
        kernels::may_remove(package, changes, snapshot)
            .map_err(|refusal| Refusal::from(refusal).of(package))?;
    }

    Ok(())
}

/// The protected list and what the batch takes along: [`may_remove_all`]
/// without the Kernels page's rules, for that page, which applies them
/// to its own list.
///
/// # Errors
///
/// [`Refusal::Protected`], [`Refusal::TakesAlong`] or
/// [`Refusal::Unread`].
pub(crate) fn protection_allows(
    packages: &[PackageName],
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refused<Refusal, Subject>> {
    protection_over(packages, &removal_batch(changes, packages), snapshot)
}

/// [`protection_allows`] over the given `batch` instead of the queue, for
/// a caller that judges the removals one after another.
///
/// # Errors
///
/// As [`protection_allows`].
pub(super) fn protection_over(
    packages: &[PackageName],
    batch: &[PackageName],
    snapshot: &Snapshot,
) -> Result<(), Refused<Refusal, Subject>> {
    let Some(first) = packages.first() else {
        return Ok(());
    };

    for package in packages {
        protected::may_remove(package).map_err(|why| Refusal::Protected(why).of(package))?;
    }

    protected::may_remove_with_cascade(batch, snapshot).map_err(|refusal| cascade(refusal, first))
}

/// # Errors
///
/// [`Refusal`] when the snapshot cannot tell, no repository offers a package to
/// install, `may_remove` keeps a package to remove, or the change cannot go
/// together with another.
pub fn toggle(
    package: &PackageName,
    wish: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused<Refusal, Subject>> {
    let installed = part_for::<InstalledPackages>(snapshot, package)?;

    // Taking a removal back needs no repository, the package is there.
    if wish.is_on() && !installed.0.contains(package) {
        let offered = part_for::<SyncPackages>(snapshot, package)?;

        if !offered.0.contains(package) {
            return Err(Refusal::NotOffered.of(package));
        }
    }

    if !wish.is_on() && installed.0.contains(package) {
        may_remove(package, changes, snapshot)?;
    }

    let mut next = changes.clone();
    next.want::<Packages>(package.clone(), wish, snapshot);
    clash::commit(changes, next, snapshot)
}

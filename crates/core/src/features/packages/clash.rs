//! Queued packages that cannot go together. pacman refuses them only once
//! the apply runs, so the click that brings the second one is refused.

mod needs;
mod room;
mod services;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

pub use room::{Room, make_room, with_rooms};
pub use services::follow;
use toolbox_plan::{PackageName, Toggle, UnitName, UnitScope};
use toolbox_state::packages::{InstalledRivals, OfferedLinks, PackageGraph, UnitOwners};
use toolbox_state::parts::InstalledPackages;

use super::aur::AurNames;
use super::graph::Graph;
use super::queue::{Refusal, queued_removals};
use crate::domains::{AurPackages, AurWish, Packages};
use crate::features::Refused;
use crate::features::toggles::Subject;
use crate::{ChangeSet, Snapshot};

/// A package the queue brings.
#[derive(Clone, Copy, Debug)]
struct Joining<'a> {
    name: &'a PackageName,
    from: Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Repository,
    /// A build the helper installs.
    Aur,
    Paru,
}

struct Queued<'a> {
    joining: Vec<Joining<'a>>,
    /// The packages the queue removes.
    leaving: BTreeSet<PackageName>,
    /// They and the dependencies that go along.
    going: BTreeSet<PackageName>,
    graph: Option<&'a PackageGraph>,
    installed: Option<&'a InstalledPackages>,
    installed_rivals: Option<&'a InstalledRivals>,
    links: Option<&'a OfferedLinks>,
    aur: Option<&'a AurNames>,
    owners: Option<&'a UnitOwners>,
    starting: BTreeSet<(UnitScope, &'a UnitName)>,
}

impl<'a> Queued<'a> {
    fn of(changes: &'a ChangeSet, snapshot: &'a Snapshot) -> Self {
        let repository = changes
            .queued_iter::<Packages>()
            .filter(|(_, wish)| wish.is_on())
            .map(|(name, _)| Joining {
                name,
                from: Source::Repository,
            });

        let builds = changes
            .queued_iter::<AurPackages>()
            .map(|(name, wish)| Joining {
                name,
                from: if wish.is_split() {
                    Source::Aur
                } else {
                    Source::Paru
                },
            });

        Self {
            joining: repository.chain(builds).collect(),
            leaving: queued_removals(changes).into_iter().collect(),
            going: going(changes, snapshot),
            graph: snapshot.part(),
            installed: snapshot.part(),
            installed_rivals: snapshot.part(),
            links: snapshot.part(),
            aur: snapshot.part(),
            owners: snapshot.part(),
            starting: services::starting(changes),
        }
    }

    fn may_join(&self, package: &PackageName) -> Result<(), Refused<Refusal, Subject>> {
        let own: Vec<Joining<'_>> = self
            .joining
            .iter()
            .copied()
            .filter(|joining| joining.name == package)
            .collect();

        if own.len() > 1 {
            return Err(Refusal::Twice.of(package));
        }

        let Some(&joining) = own.first() else {
            return Ok(());
        };

        let stays = |name: &PackageName| !self.going.contains(name);

        if let Some(rival) = self.installed_rival(joining, stays) {
            return Err(Refusal::Conflicts.of(rival));
        }

        if let Some((pulled, rival)) = self.pulled_rivals(package, stays) {
            let both = Subject::pair(pulled, rival);
            return Err(Refused::new(Refusal::NeedsConflicting, both));
        }

        self.joining
            .iter()
            .find(|other| self.conflict(joining, **other))
            .map_or(Ok(()), |other| Err(Refusal::ConflictsQueued.of(other.name)))?;

        self.needs_leaving(package)
            .map_or(Ok(()), |needed| Err(Refusal::NeedsLeaving.of(needed)))
    }

    /// `went` are the packages that made room before the click.
    fn may_stay(&self, went: &BTreeSet<PackageName>) -> Result<(), Refused<Refusal, Subject>> {
        let back = |name: &PackageName| went.contains(name) && !self.going.contains(name);

        self.joining
            .iter()
            .find(|joining| {
                self.installed_rival(**joining, back).is_some()
                    || self.pulled_rivals(joining.name, back).is_some()
            })
            .map_or(Ok(()), |joining| Err(Refusal::MakesRoom.of(joining.name)))
    }

    /// The first installed package `counts` names that `joining` cannot
    /// stand beside.
    fn installed_rival(
        &self,
        joining: Joining<'_>,
        counts: impl Fn(&PackageName) -> bool,
    ) -> Option<&'a PackageName> {
        self.installed?
            .0
            .iter()
            .filter(|name| *name != joining.name && counts(name))
            .find(|name| match joining.from {
                Source::Repository => self
                    .installed_rivals
                    .is_some_and(|rivals| rivals.0.contains(joining.name, name)),
                Source::Aur => self.keeps_apart(joining.name, name),
                Source::Paru => false,
            })
    }

    fn conflict(&self, one: Joining<'_>, other: Joining<'_>) -> bool {
        match (one.from, other.from) {
            (Source::Paru, _) | (_, Source::Paru) => false,
            (Source::Repository, Source::Repository) => self
                .links
                .is_some_and(|links| links.rivals.contains(one.name, other.name)),
            (Source::Aur, _) | (_, Source::Aur) => {
                one.name != other.name && self.keeps_apart(one.name, other.name)
            }
        }
    }

    /// Whether pacman refuses the AUR package `build` beside `other`,
    /// whichever of the two names the conflict.
    fn keeps_apart(&self, build: &PackageName, other: &PackageName) -> bool {
        self.claims(build, other) || self.claims(other, build)
    }

    /// Whether the AUR package `build` names `other` as its conflict, or
    /// something `other` provides.
    fn claims(&self, build: &PackageName, other: &PackageName) -> bool {
        let provides = |name: &PackageName| {
            self.links
                .and_then(|links| links.providers.get(name.as_str()))
                .is_some_and(|providers| providers.contains(other))
        };

        self.aur
            .and_then(|aur| aur.conflicts.get(build))
            .is_some_and(|conflicts| conflicts.iter().any(|name| name == other || provides(name)))
    }
}

/// The installed package that stays and that the build of `package` cannot
/// stand beside.
pub fn rival_of_build(
    package: &PackageName,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Option<PackageName> {
    let queue = Queued::of(changes, snapshot);
    let build = Joining {
        name: package,
        from: Source::Aur,
    };

    queue
        .installed_rival(build, |name| !queue.going.contains(name))
        .cloned()
}

/// Makes `next`, a copy of `changes` with a click in it, the queue, with
/// the services of a removed package switched off.
///
/// # Errors
///
/// As [`allowed`], and `changes` stay as they are.
pub fn commit(
    changes: &mut ChangeSet,
    mut next: ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refused<Refusal, Subject>> {
    allowed(changes, &next, snapshot)?;
    follow(changes, &mut next, snapshot);
    *changes = next;
    Ok(())
}

/// Checks `after`, the queue a click made of `before`. Only what the click
/// changed is judged, so a pair the queue held before stands in the way of
/// no other click, and a click that swaps two packages is judged as a whole.
///
/// Paru asks about a conflict itself, so its own builds conflict with
/// nothing here. What the snapshot lacks is not checked.
///
/// # Errors
///
/// [`Refusal::Conflicts`], [`Refusal::NeedsConflicting`],
/// [`Refusal::ConflictsQueued`], [`Refusal::Twice`], [`Refusal::NeedsLeaving`],
/// [`Refusal::NeededBy`], [`Refusal::ServiceQueued`], [`Refusal::OwnerLeaving`]
/// or [`Refusal::MakesRoom`].
pub fn allowed(
    before: &ChangeSet,
    after: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refused<Refusal, Subject>> {
    let queue = Queued::of(after, snapshot);
    queue
        .joining
        .iter()
        .map(|joining| joining.name)
        .filter(|name| !joins_alike(name, before, after))
        .try_for_each(|name| queue.may_join(name))?;

    let held = Queued::of(before, snapshot);
    queue.may_leave(&held)?;
    queue.services_stay(&held)?;
    queue.may_stay(&held.going)
}

/// Whether `before` brings `package` the same way as `after`.
fn joins_alike(package: &PackageName, before: &ChangeSet, after: &ChangeSet) -> bool {
    let repository = |changes: &ChangeSet| changes.wish::<Packages>(package) == Some(&Toggle::On);
    let split = |changes: &ChangeSet| changes.wish::<AurPackages>(package).map(AurWish::is_split);

    repository(before) == repository(after) && split(before) == split(after)
}

/// The removals of `changes` with the dependencies they take along.
fn going(changes: &ChangeSet, snapshot: &Snapshot) -> BTreeSet<PackageName> {
    let removals = queued_removals(changes);
    let along = snapshot
        .part::<PackageGraph>()
        .filter(|_| !removals.is_empty())
        .map(|graph| Graph::new(&graph.0).takes_along(&removals))
        .unwrap_or_default();

    removals.into_iter().chain(along).collect()
}

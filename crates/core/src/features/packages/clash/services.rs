//! Services against the packages they come from. systemd cannot switch a
//! unit on whose file went with its package.

use std::collections::BTreeSet;

use toolbox_plan::{PackageName, Toggle, UnitName, UnitScope};
use toolbox_state::parts::{EnabledUnits, EnabledUserUnits};

use super::{Queued, Source};
use crate::domains::{SystemUnits, UserUnits};
use crate::features::Refused;
use crate::features::packages::queue::Refusal;
use crate::features::services::critical;
use crate::features::toggles::Subject;
use crate::{ChangeSet, Snapshot};

impl Queued<'_> {
    /// Every service that starts at boot against the packages that go. A
    /// pair `before` held already is left alone.
    pub(super) fn services_stay(&self, before: &Self) -> Result<(), Refused<Refusal, Subject>> {
        let Some(owners) = self.owners else {
            return Ok(());
        };

        for &(scope, unit) in &self.starting {
            let Some(owner) = owners.owner(scope, unit) else {
                continue;
            };

            if !self.going.contains(owner) {
                continue;
            }

            if !before.starting.contains(&(scope, unit)) {
                return Err(Refusal::OwnerLeaving.of(owner));
            }

            if !before.going.contains(owner) {
                let unit = Subject::Unit(unit.clone());
                return Err(Refused::new(Refusal::ServiceQueued, unit));
            }
        }

        Ok(())
    }

    /// The services that start at boot now and lose their package. Not
    /// among them is what the session lives on, and a service whose package
    /// leaves for another version of it. What goes along with a removal is
    /// only an estimate, so its services stay too.
    fn stranded(&self, snapshot: &Snapshot) -> BTreeSet<(UnitScope, UnitName)> {
        let Some(owners) = self.owners.filter(|_| !self.leaving.is_empty()) else {
            return BTreeSet::new();
        };

        let system = snapshot
            .part::<EnabledUnits>()
            .into_iter()
            .flat_map(|units| &units.0)
            .map(|unit| (UnitScope::System, unit));

        let user = snapshot
            .part::<EnabledUserUnits>()
            .into_iter()
            .flat_map(|units| &units.0)
            .map(|unit| (UnitScope::User, unit));

        system
            .chain(user)
            .filter(|(scope, unit)| {
                owners.owner(*scope, unit).is_some_and(|owner| {
                    self.leaving.contains(owner) && !self.is_replaced(owner) && !critical(unit)
                })
            })
            .map(|(scope, unit)| (scope, unit.clone()))
            .collect()
    }

    /// Whether a queued package takes the place of `package`. Paru's own
    /// builds count here as well.
    fn is_replaced(&self, package: &PackageName) -> bool {
        self.joining.iter().any(|joining| match joining.from {
            Source::Repository => self
                .installed_rivals
                .is_some_and(|rivals| rivals.0.contains(joining.name, package)),
            Source::Aur | Source::Paru => self.keeps_apart(joining.name, package),
        })
    }
}

/// Switches the services off that `changes` strands and `before` did not,
/// and takes that back for the ones that are not stranded any more.
pub fn follow(before: &ChangeSet, changes: &mut ChangeSet, snapshot: &Snapshot) {
    let was = Queued::of(before, snapshot).stranded(snapshot);
    let now = Queued::of(changes, snapshot).stranded(snapshot);

    for (scope, unit) in now.difference(&was) {
        want_off(*scope, unit, changes, snapshot);
    }

    for (scope, unit) in was.difference(&now) {
        match scope {
            UnitScope::System if changes.wish::<SystemUnits>(unit) == Some(&Toggle::Off) => {
                changes.remove::<SystemUnits>(unit);
            }
            UnitScope::User if changes.wish::<UserUnits>(unit) == Some(&Toggle::Off) => {
                changes.remove::<UserUnits>(unit);
            }
            UnitScope::System | UnitScope::User => {}
        }
    }
}

fn want_off(scope: UnitScope, unit: &UnitName, changes: &mut ChangeSet, snapshot: &Snapshot) {
    match scope {
        UnitScope::System => changes.want::<SystemUnits>(unit.clone(), Toggle::Off, snapshot),
        UnitScope::User => changes.want::<UserUnits>(unit.clone(), Toggle::Off, snapshot),
    }
}

/// The units the queue starts at boot.
pub(super) fn starting(changes: &ChangeSet) -> BTreeSet<(UnitScope, &UnitName)> {
    let on = |(unit, wish): (_, &Toggle)| wish.is_on().then_some(unit);
    let system = changes.queued_iter::<SystemUnits>().filter_map(on);
    let user = changes.queued_iter::<UserUnits>().filter_map(on);

    system
        .map(|unit| (UnitScope::System, unit))
        .chain(user.map(|unit| (UnitScope::User, unit)))
        .collect()
}

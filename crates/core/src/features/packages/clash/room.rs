//! What makes room for a queued AUR build. The old package goes right
//! before the finished build is installed, so a build that fails leaves it
//! in place.

use std::collections::{BTreeMap, BTreeSet};

use toolbox_plan::{
    PackageName, PlannedAction, RootAction, TargetList, Toggle, UnitName, UnitScope, UserAction,
    protection,
};
use toolbox_state::packages::{PackageGraph, UnitOwners};

use super::{Queued, Source};
use crate::domain::Domain as _;
use crate::domains::{AurPackages, AurWish, Packages, SystemUnits, UserUnits};
use crate::features::packages::aur::build;
use crate::features::packages::graph::Graph;
use crate::features::packages::queue::queued_removals;
use crate::{ChangeSet, Snapshot};

/// What goes once the packages of `base` are built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    base: PackageName,
    packages: BTreeSet<PackageName>,
    /// Dependencies nothing needs any more, unless the build does.
    along: BTreeSet<PackageName>,
    /// The queued services of `packages` that go off.
    units: BTreeSet<(UnitScope, UnitName)>,
}

/// When a queued removal runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Turn {
    First,
    /// Before the install of the pkgbase at this place of the build order.
    Build(usize),
}

impl Room {
    /// Services first: systemd cannot switch one off whose file is gone.
    fn steps(&self) -> impl Iterator<Item = PlannedAction> {
        let units = |wanted: UnitScope| {
            let units = self.units.iter().filter(move |(scope, _)| *scope == wanted);
            TargetList::new(units.map(|(_, unit)| unit.clone())).ok()
        };

        let packages = TargetList::new(self.packages.iter().cloned()).ok();

        [
            units(UnitScope::User)
                .map(|units| PlannedAction::User(UserAction::DisableUserUnits { units })),
            units(UnitScope::System)
                .map(|units| PlannedAction::Root(RootAction::DisableUnits { units })),
            packages.map(|packages| PlannedAction::Root(RootAction::MakeRoom { packages })),
        ]
        .into_iter()
        .flatten()
    }

    /// The queued changes these steps carry out, by domain and key.
    pub fn changes(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let packages = self
            .packages
            .iter()
            .map(|name| (Packages::ID, name.as_str()));

        let units = self.units.iter().map(|(scope, unit)| match scope {
            UnitScope::System => (SystemUnits::ID, unit.as_str()),
            UnitScope::User => (UserUnits::ID, unit.as_str()),
        });

        packages.chain(units)
    }
}

impl Queued<'_> {
    /// Whether an install that runs before every split build cannot stand
    /// beside `leaving`.
    fn is_in_the_way(
        &self,
        leaving: &PackageName,
        from_repositories: &BTreeSet<&PackageName>,
    ) -> bool {
        let rivals = |name: &PackageName| {
            self.installed_rivals
                .is_some_and(|rivals| rivals.0.contains(name, leaving))
        };

        from_repositories.iter().any(|name| rivals(name))
            || self.joining.iter().any(|joining| match joining.from {
                Source::Repository => rivals(joining.name),
                Source::Paru => self.keeps_apart(joining.name, leaving),
                Source::Aur => false,
            })
    }
}

/// Gives each queued build whose order was read the removals that wait
/// for it. A removal a repository package or paru's own build needs keeps
/// its place before all builds.
pub fn make_room(changes: &mut ChangeSet, snapshot: &Snapshot) {
    let rooms = rooms(changes, snapshot);

    for (package, mut wish) in changes.queued::<AurPackages>() {
        let AurWish::Built(built) = &mut wish else {
            continue;
        };

        built.room = rooms
            .iter()
            .filter(|room| built.order.builds.iter().any(|one| one.base == room.base))
            .cloned()
            .collect();

        changes.want::<AurPackages>(package, wish, snapshot);
    }
}

fn rooms(changes: &ChangeSet, snapshot: &Snapshot) -> Vec<Room> {
    let orders: Vec<_> = changes
        .queued_iter::<AurPackages>()
        .filter_map(|(_, wish)| wish.built())
        .map(|built| &built.order)
        .collect();

    let queue = Queued::of(changes, snapshot);
    let bases = build::by_base(orders.iter().copied());
    let from_repositories: BTreeSet<&PackageName> = orders
        .iter()
        .flat_map(|order| &order.repo)
        .map(|install| &install.name)
        .collect();

    let turn_of = |leaving: &PackageName| {
        if queue.is_in_the_way(leaving, &from_repositories) {
            return Some(Turn::First);
        }

        bases
            .iter()
            .position(|(_, names)| names.iter().any(|name| queue.keeps_apart(name, leaving)))
            .map(Turn::Build)
    };

    let none = PackageGraph::default();
    let graph = Graph::new(&snapshot.part().unwrap_or(&none).0);
    let turns = in_turn(&queued_removals(changes), &graph, turn_of);
    let mut gone: Vec<PackageName> = turns
        .iter()
        .filter(|(_, turn)| **turn == Turn::First)
        .map(|(name, _)| name.clone())
        .collect();

    let mut rooms = Vec::new();

    for (place, (base, _)) in bases.iter().enumerate() {
        let packages: BTreeSet<PackageName> = turns
            .iter()
            .filter(|(_, turn)| **turn == Turn::Build(place))
            .map(|(name, _)| name.clone())
            .collect();

        if packages.is_empty() {
            continue;
        }

        let before = graph.takes_along(&gone);
        gone.extend(packages.iter().cloned());

        rooms.push(Room {
            base: base.clone(),
            along: graph
                .takes_along(&gone)
                .into_iter()
                .filter(|name| !before.contains(name) && protection(name).is_none())
                .collect(),
            units: units_off(changes, snapshot, &packages),
            packages,
        });
    }

    rooms
}

/// The turn of each of the queued `removals`. pacman removes a package
/// only once nothing installed needs it, so one that needs another goes no
/// later, and one that makes no room waits for what still needs it.
fn in_turn(
    removals: &[PackageName],
    graph: &Graph<'_>,
    turn_of: impl Fn(&PackageName) -> Option<Turn>,
) -> BTreeMap<PackageName, Turn> {
    let own: BTreeMap<&PackageName, Turn> = removals
        .iter()
        .filter_map(|name| Some((name, turn_of(name)?)))
        .collect();

    let needs: BTreeMap<&PackageName, BTreeSet<&PackageName>> = removals
        .iter()
        .map(|name| (name, graph.all_needs(name)))
        .collect();

    let makes_room: BTreeMap<&PackageName, Turn> = own
        .iter()
        .map(|(name, own_turn)| {
            let needed = needs.get(name).into_iter().flatten();
            let earliest = needed.filter_map(|needed| own.get(needed)).min();
            (
                *name,
                earliest.map_or(*own_turn, |turn| *turn.min(own_turn)),
            )
        })
        .collect();

    removals
        .iter()
        .map(|name| {
            let turn = makes_room.get(name).copied().unwrap_or_else(|| {
                makes_room
                    .iter()
                    .filter(|(user, _)| needs.get(*user).is_some_and(|all| all.contains(name)))
                    .map(|(_, turn)| *turn)
                    .max()
                    .unwrap_or(Turn::First)
            });

            (name.clone(), turn)
        })
        .collect()
}

/// The services of `packages` that wait to be switched off.
fn units_off(
    changes: &ChangeSet,
    snapshot: &Snapshot,
    packages: &BTreeSet<PackageName>,
) -> BTreeSet<(UnitScope, UnitName)> {
    let Some(owners) = snapshot.part::<UnitOwners>() else {
        return BTreeSet::new();
    };

    let off = |scope| {
        move |(unit, wish): (&UnitName, &Toggle)| (!wish.is_on()).then(|| (scope, unit.clone()))
    };

    let system = changes.queued_iter::<SystemUnits>();
    let user = changes.queued_iter::<UserUnits>();

    system
        .filter_map(off(UnitScope::System))
        .chain(user.filter_map(off(UnitScope::User)))
        .filter(|(scope, unit)| {
            owners
                .owner(*scope, unit)
                .is_some_and(|owner| packages.contains(owner))
        })
        .collect()
}

/// The `actions` of the builds with what makes room for each before its
/// install, and the dependencies that may be left over at the end.
pub fn with_rooms(actions: Vec<PlannedAction>, rooms: &[Room]) -> Vec<PlannedAction> {
    let mut left_over: BTreeSet<PackageName> = BTreeSet::new();
    let mut steps = Vec::with_capacity(actions.len());

    for action in actions {
        let room = rooms.iter().find(|room| {
            matches!(&action, PlannedAction::User(UserAction::BuildAur { base, run: _ }) if *base == room.base)
        });

        if let PlannedAction::Root(RootAction::RemoveMakeDependencies { packages }) = action {
            left_over.extend(packages.iter().cloned());
            continue;
        }

        steps.push(action);
        if let Some(room) = room {
            steps.extend(room.steps());
            left_over.extend(room.along.iter().cloned());
        }
    }

    steps.extend(
        TargetList::new(left_over)
            .ok()
            .map(|packages| PlannedAction::Root(RootAction::RemoveMakeDependencies { packages })),
    );

    steps
}

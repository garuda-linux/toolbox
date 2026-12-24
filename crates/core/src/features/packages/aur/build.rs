//! The plan of the AUR builds on the split path: the review, the repository
//! packages, then each pkgbase built as the user and installed by the helper,
//! and the make dependencies removed last.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use toolbox_plan::{
    BuildRun, InstallReason, PackageName, PlannedAction, RootAction, TargetList, UserAction,
    protection,
};
use toolbox_state::aur::order::{AurOrder, Role};
use toolbox_text::OutsideText;

/// What stops a plan. Paru's `MISSING` names are outside text. A queued name
/// that no order mentions is one the user asked for.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("paru names no package for some queued names")]
pub struct MissingOrderError {
    pub paru: Vec<OutsideText>,
    pub unordered: Vec<PackageName>,
}

/// The lines of all orders, each name once.
struct Merged {
    repo: Vec<(PackageName, Role)>,
    aur: Vec<(PackageName, Role)>,
    /// The pkgbase of each built package, the first order that names it
    /// decides.
    pkgbases: BTreeMap<PackageName, PackageName>,
}

impl Merged {
    fn of<'order>(orders: impl IntoIterator<Item = &'order AurOrder>) -> Self {
        let mut merged = Self {
            repo: Vec::new(),
            aur: Vec::new(),
            pkgbases: BTreeMap::new(),
        };

        for order in orders {
            for line in &order.repo {
                merge(&mut merged.repo, &line.name, line.role);
            }

            for build in &order.builds {
                merge(&mut merged.aur, &build.name, build.role);
                merged
                    .pkgbases
                    .entry(build.name.clone())
                    .or_insert_with(|| build.base.clone());
            }
        }

        merged
    }

    /// The pkgbases in the order their first package appears.
    fn bases(&self) -> Vec<PackageName> {
        let mut bases: Vec<PackageName> = Vec::new();
        for (name, _) in &self.aur {
            if let Some(base) = self.pkgbases.get(name)
                && !bases.contains(base)
            {
                bases.push(base.clone());
            }
        }

        bases
    }

    fn actions(&self, run: &BuildRun, installed: &BTreeSet<PackageName>) -> Vec<PlannedAction> {
        let bases = self.bases();
        let mut actions = Vec::new();

        if let Ok(bases) = TargetList::new(bases.iter().cloned()) {
            actions.push(PlannedAction::User(UserAction::ReviewAur { bases }));
        }

        let targets = names_with(&self.repo, |role| role == Role::Target);
        let dependencies = names_with(&self.repo, |role| role != Role::Target);
        if let Ok(packages) = TargetList::new(targets) {
            actions.push(PlannedAction::Root(RootAction::InstallPackages {
                packages,
            }));
        }

        if let Ok(packages) = TargetList::new(dependencies) {
            actions.push(PlannedAction::Root(RootAction::InstallDependencies {
                packages,
            }));
        }

        let mut built: BTreeMap<&PackageName, Vec<(PackageName, InstallReason)>> = BTreeMap::new();
        for (name, role) in &self.aur {
            if let Some(base) = self.pkgbases.get(name) {
                built
                    .entry(base)
                    .or_default()
                    .push((name.clone(), reason_of(name, *role, installed)));
            }
        }

        for base in &bases {
            actions.push(PlannedAction::User(UserAction::BuildAur {
                base: base.clone(),
                run: run.clone(),
            }));

            if let Some(built) = built.get(base) {
                actions.extend(installs(run, built));
            }
        }

        if let Ok(packages) = TargetList::new(self.make_only(installed)) {
            actions.push(PlannedAction::Root(RootAction::RemoveMakeDependencies {
                packages,
            }));
        }

        actions
    }

    /// The MAKE names that were not installed before the build. A protected
    /// name stays.
    fn make_only(&self, installed: &BTreeSet<PackageName>) -> BTreeSet<PackageName> {
        self.repo
            .iter()
            .chain(self.aur.iter())
            .filter(|(name, role)| {
                *role == Role::Make && !installed.contains(name) && protection(name).is_none()
            })
            .map(|(name, _)| name.clone())
            .collect()
    }
}

/// What the build of one order does: the pkgbases in build order and the
/// repository packages it installs as dependencies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outline {
    pub bases: Vec<PackageName>,
    pub dependencies: Vec<PackageName>,
}

/// The pkgbases of `orders` in build order, each with the packages it makes.
pub(crate) fn by_base<'order>(
    orders: impl IntoIterator<Item = &'order AurOrder>,
) -> Vec<(PackageName, Vec<PackageName>)> {
    let merged = Merged::of(orders);

    merged
        .bases()
        .into_iter()
        .map(|base| {
            let names = merged
                .pkgbases
                .iter()
                .filter(|(_, of)| **of == base)
                .map(|(name, _)| name.clone())
                .collect();

            (base, names)
        })
        .collect()
}

pub(crate) fn outline(order: &AurOrder) -> Outline {
    let merged = Merged::of([order]);

    Outline {
        bases: merged.bases(),
        dependencies: names_with(&merged.repo, |role| role != Role::Target).collect(),
    }
}

/// Merges the orders of the queued packages into one plan. A repeated line
/// keeps the position of its first occurrence and the strongest role.
///
/// # Errors
///
/// [`MissingOrderError`] when an order has a `MISSING` line or a queued name
/// is in no order. No plan is made then.
pub(crate) fn plan(
    queued: &[PackageName],
    orders: &[AurOrder],
    run: &BuildRun,
    installed: &BTreeSet<PackageName>,
) -> Result<Vec<PlannedAction>, MissingOrderError> {
    check(queued, orders)?;
    Ok(Merged::of(orders).actions(run, installed))
}

/// # Errors
///
/// [`MissingOrderError`] for each `MISSING` line and each queued name in no
/// order.
fn check(queued: &[PackageName], orders: &[AurOrder]) -> Result<(), MissingOrderError> {
    let mut paru: Vec<OutsideText> = Vec::new();
    for line in orders.iter().flat_map(|order| order.missing.iter()) {
        if !paru.contains(line) {
            paru.push(line.clone());
        }
    }

    let unordered: Vec<PackageName> = queued
        .iter()
        .filter(|name| !orders.iter().any(|order| mentions(order, name)))
        .cloned()
        .collect();

    if paru.is_empty() && unordered.is_empty() {
        Ok(())
    } else {
        Err(MissingOrderError { paru, unordered })
    }
}

pub(crate) fn mentions(order: &AurOrder, name: &PackageName) -> bool {
    order.repo.iter().any(|line| line.name == *name)
        || order.builds.iter().any(|build| build.name == *name)
}

fn merge(lines: &mut Vec<(PackageName, Role)>, name: &PackageName, role: Role) {
    match lines.iter_mut().find(|(known, _)| known == name) {
        Some((_, kept)) => *kept = stronger(*kept, role),
        None => lines.push((name.clone(), role)),
    }
}

/// TARGET over DEP over MAKE.
const fn stronger(left: Role, right: Role) -> Role {
    match (left, right) {
        (Role::Target, _) | (_, Role::Target) => Role::Target,
        (Role::Dependency, _) | (_, Role::Dependency) => Role::Dependency,
        (Role::Make, Role::Make) => Role::Make,
    }
}

fn names_with(
    lines: &[(PackageName, Role)],
    wanted: impl Fn(Role) -> bool,
) -> impl Iterator<Item = PackageName> {
    lines
        .iter()
        .filter(move |(_, role)| wanted(*role))
        .map(|(name, _)| name.clone())
}

/// The install of one base's packages in one `pacman -U`, since pacman
/// moves a file between them only inside one transaction.
///
/// One reason for all is set by the install. With several it sets none: an
/// installed package keeps its own, and the new dependencies are marked.
fn installs(run: &BuildRun, built: &[(PackageName, InstallReason)]) -> Vec<PlannedAction> {
    let Ok(packages) = TargetList::new(built.iter().map(|(name, _)| name.clone())) else {
        return Vec::new();
    };

    let shared = built
        .first()
        .map(|(_, reason)| *reason)
        .filter(|first| built.iter().all(|(_, reason)| reason == first));

    let mut actions = vec![PlannedAction::Root(RootAction::InstallBuilt {
        run: run.clone(),
        packages,
        reason: shared.unwrap_or(InstallReason::Keep),
    })];

    let dependencies = built
        .iter()
        .filter(|(_, reason)| shared.is_none() && *reason == InstallReason::Dependency)
        .map(|(name, _)| name.clone());

    if let Ok(marked) = TargetList::new(dependencies) {
        actions.push(PlannedAction::Root(RootAction::MarkDependencies {
            packages: marked,
        }));
    }

    actions
}

/// A package that is installed keeps its reason. A queued target is
/// explicit, any other package is a dependency.
fn reason_of(name: &PackageName, role: Role, installed: &BTreeSet<PackageName>) -> InstallReason {
    if installed.contains(name) {
        return InstallReason::Keep;
    }

    match role {
        Role::Target => InstallReason::Explicit,
        Role::Dependency | Role::Make => InstallReason::Dependency,
    }
}

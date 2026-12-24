//! micro is installed and micro-git, built from the AUR, takes its place.

use std::collections::{BTreeMap, BTreeSet};

use toolbox_plan::{BuildRun, PlannedAction, RootAction, StepId, TargetList, Toggle, UserAction};
use toolbox_state::aur::AurRoute;
use toolbox_state::aur::order::{AurBuild, AurOrder, Role};
use toolbox_state::packages::{
    InstallReason, InstalledRivals, LocalNode, OfferedLinks, PackageGraph, UnitOwners,
};
use toolbox_state::parts::{EnabledUnits, EnabledUserUnits, InstalledPackages, SyncPackages};

use super::pair;
use crate::domains::BuildOrder;
use crate::features::packages::aur::{self, AurNames, give_order, make_room, needing_orders};
use crate::features::packages::queue;
use crate::test_support::{actions, commands, outcomes, package, packages, stopped_at, unit};
use crate::{ChangeSet, Outcome, Snapshot, plan};

/// Installed packages with what each needs, and AUR packages with what
/// each conflicts with.
fn system(installed: &[(&str, &[&str])], builds: &[(&str, &[&str])]) -> Snapshot {
    let names: Vec<&str> = installed.iter().map(|(name, _)| *name).collect();
    let mut offered = names.clone();
    offered.push("zellij");

    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(packages(&names)));
    snapshot.insert(SyncPackages(packages(&offered)));
    snapshot.insert(OfferedLinks::default());
    snapshot.insert(AurRoute::Accepted);
    snapshot.insert(AurNames {
        names: builds.iter().map(|(name, _)| package(name)).collect(),
        conflicts: builds
            .iter()
            .map(|(name, with)| (package(name), packages(with).into_iter().collect()))
            .collect(),
    });
    snapshot.insert(PackageGraph(
        installed
            .iter()
            .map(|(name, needs)| LocalNode {
                name: package(name),
                depends: needs.iter().map(|&need| need.to_owned()).collect(),
                provides: Vec::new(),
                optional: Vec::new(),
                reason: if name.starts_with("lib") {
                    InstallReason::Dependency
                } else {
                    InstallReason::Explicit
                },
            })
            .collect(),
    ));

    snapshot
}

fn queued(snapshot: &Snapshot, removed: &[&str], builds: &[&str]) -> ChangeSet {
    let mut changes = ChangeSet::default();
    for name in removed {
        queue::toggle(&package(name), Toggle::Off, snapshot, &mut changes).unwrap();
    }

    for name in builds {
        aur::toggle(&package(name), Toggle::On, snapshot, &mut changes).unwrap();
    }

    changes
}

/// The order of each queued build, as an apply reads it: `bases` in build
/// order, each a package of its own.
fn read(changes: &mut ChangeSet, snapshot: &Snapshot, orders: &[(&str, &[&str])]) {
    let orders: BTreeMap<&str, &[&str]> = orders.iter().copied().collect();

    for package_name in needing_orders(changes) {
        let bases = orders
            .get(package_name.as_str())
            .copied()
            .unwrap_or_default();

        let builds = bases
            .iter()
            .chain([&package_name.as_str()])
            .map(|name| AurBuild {
                role: if *name == package_name.as_str() {
                    Role::Target
                } else {
                    Role::Dependency
                },
                base: package(name),
                name: package(name),
            })
            .collect();

        let order = BuildOrder {
            order: AurOrder {
                builds,
                ..AurOrder::default()
            },
            run: BuildRun::new("1a2b").unwrap(),
            installed: BTreeSet::new(),
            room: Vec::new(),
        };

        give_order(changes, snapshot, &package_name, Some(order));
    }

    make_room(changes, snapshot);
}

fn names(list: &TargetList<impl AsRef<str>>) -> String {
    let names: Vec<&str> = list.iter().map(AsRef::as_ref).collect();
    names.join(" ")
}

/// The steps of the plan after the review, in short words.
fn planned(changes: &ChangeSet) -> Vec<String> {
    actions(changes)
        .iter()
        .skip(1)
        .map(|action| match action {
            PlannedAction::User(UserAction::BuildAur { base, run: _ }) => format!("build {base}"),
            PlannedAction::User(UserAction::DisableUserUnits { units }) => {
                format!("user off {}", names(units))
            }
            PlannedAction::Root(RootAction::DisableUnits { units }) => {
                format!("off {}", names(units))
            }
            PlannedAction::Root(RootAction::RemovePackages { packages }) => {
                format!("remove {}", names(packages))
            }
            PlannedAction::Root(RootAction::DownloadPackages {
                packages,
                removed: _,
            }) => {
                format!("download {}", names(packages))
            }
            PlannedAction::Root(RootAction::InstallPackages { packages }) => {
                format!("add {}", names(packages))
            }
            PlannedAction::Root(RootAction::MakeRoom { packages }) => {
                format!("make room {}", names(packages))
            }
            PlannedAction::Root(RootAction::InstallBuilt {
                run: _,
                packages,
                reason: _,
            }) => format!("install {}", names(packages)),
            PlannedAction::Root(RootAction::RemoveMakeDependencies { packages }) => {
                format!("clean {}", names(packages))
            }
            PlannedAction::Root(_) | PlannedAction::User(_) => format!("{action:?}"),
        })
        .collect()
}

#[test]
fn the_old_package_goes_once_its_replacement_is_built() {
    let snapshot = system(
        &[("micro", &[]), ("vlc", &[])],
        &[("micro-git", &["micro"])],
    );

    let mut changes = queued(&snapshot, &["micro", "vlc"], &["micro-git"]);
    read(&mut changes, &snapshot, &[]);

    assert_eq!(
        planned(&changes),
        [
            "remove vlc",
            "build micro-git",
            "make room micro",
            "install micro-git"
        ]
    );
}

/// The installed build names the conflict, the plain package does not.
#[test]
fn an_installed_build_makes_room_for_the_plain_package() {
    let snapshot = system(
        &[("micro-git", &[])],
        &[("micro", &[]), ("micro-git", &["micro"])],
    );

    let mut changes = queued(&snapshot, &["micro-git"], &["micro"]);
    read(&mut changes, &snapshot, &[]);

    assert_eq!(
        planned(&changes),
        ["build micro", "make room micro-git", "install micro"]
    );
}

#[test]
fn a_build_that_fails_leaves_the_old_package_queued_for_removal() {
    let snapshot = system(
        &[("micro", &[]), ("vlc", &[])],
        &[("micro-git", &["micro"])],
    );

    let mut changes = queued(&snapshot, &["micro", "vlc"], &["micro-git"]);
    read(&mut changes, &snapshot, &[]);

    stopped_at(&mut changes, 3);
    let mut now = snapshot;
    now.insert(InstalledPackages(packages(&["micro"])));
    changes.reconcile(&now);

    assert_eq!(
        outcomes(&changes),
        [
            ("micro".to_owned(), Outcome::Untried),
            (
                "micro-git".to_owned(),
                Outcome::Failed {
                    step: StepId::new(3)
                }
            ),
        ]
    );
}

/// Every apply reads the orders again, and without them nothing is held
/// back for a build.
#[test]
fn a_build_without_its_order_holds_no_removal_back() {
    let snapshot = system(&[("micro", &[])], &[("micro-git", &["micro"])]);
    let mut changes = queued(&snapshot, &["micro"], &["micro-git"]);
    read(&mut changes, &snapshot, &[]);
    give_order(&mut changes, &snapshot, &package("micro-git"), None);

    assert_eq!(
        commands(&plan(&changes)),
        ["pacman -Rns --noconfirm -- micro"]
    );
}

/// Both may need the library, so it goes only when nothing does after the
/// install.
#[test]
fn the_dependencies_of_the_old_package_are_looked_at_last() {
    let snapshot = system(
        &[("libmicro", &[]), ("micro", &["libmicro"])],
        &[("micro-git", &["micro"])],
    );

    let mut changes = queued(&snapshot, &["micro"], &["micro-git"]);
    read(&mut changes, &snapshot, &[]);

    assert_eq!(
        planned(&changes),
        [
            "build micro-git",
            "make room micro",
            "install micro-git",
            "clean libmicro"
        ]
    );
}

/// pacman refuses to remove what an installed package needs, so what the
/// old package needs waits with it, and its service with them.
#[test]
fn what_the_old_package_needs_waits_with_it() {
    let mut snapshot = system(
        &[("runtime", &[]), ("micro", &["runtime"])],
        &[("micro-git", &["micro"])],
    );

    snapshot.insert(EnabledUnits([unit("runtime.service")].into()));
    snapshot.insert(EnabledUserUnits([unit("runtime.timer")].into()));
    snapshot.insert(UnitOwners {
        system: [(unit("runtime.service"), package("runtime"))].into(),
        user: [(unit("runtime.timer"), package("runtime"))].into(),
    });

    let mut changes = queued(&snapshot, &["micro", "runtime"], &["micro-git"]);
    read(&mut changes, &snapshot, &[]);

    assert_eq!(
        planned(&changes),
        [
            "build micro-git",
            "user off runtime.timer",
            "off runtime.service",
            "make room micro runtime",
            "install micro-git"
        ]
    );
}

#[test]
fn each_build_waits_with_its_own_removal() {
    let snapshot = system(
        &[("micro", &[]), ("vlc", &[])],
        &[("micro-git", &["micro"]), ("vlc-git", &["vlc"])],
    );

    let mut changes = queued(&snapshot, &["micro", "vlc"], &["micro-git", "vlc-git"]);
    read(&mut changes, &snapshot, &[]);

    assert_eq!(
        planned(&changes),
        [
            "build micro-git",
            "make room micro",
            "install micro-git",
            "build vlc-git",
            "make room vlc",
            "install vlc-git"
        ]
    );
}

/// core-git is built first and cannot stand beside core, which app needs.
#[test]
fn a_package_that_needs_another_goes_with_it() {
    let snapshot = system(
        &[("app", &["core"]), ("core", &[])],
        &[("app-git", &["app"]), ("core-git", &["core"])],
    );

    let mut changes = queued(&snapshot, &["app", "core"], &["app-git"]);
    read(&mut changes, &snapshot, &[("app-git", &["core-git"])]);

    assert_eq!(
        planned(&changes),
        [
            "build core-git",
            "make room app core",
            "install core-git",
            "build app-git",
            "install app-git"
        ]
    );
}

/// zellij comes from a repository, which pacman installs before any build.
#[test]
fn a_removal_a_repository_package_needs_too_keeps_its_place() {
    let mut snapshot = system(&[("micro", &[])], &[("micro-git", &["micro"])]);
    snapshot.insert(InstalledRivals(
        core::iter::once(pair("zellij", "micro")).collect(),
    ));

    let mut changes = queued(&snapshot, &["micro"], &["micro-git"]);
    queue::toggle(&package("zellij"), Toggle::On, &snapshot, &mut changes).unwrap();
    read(&mut changes, &snapshot, &[]);

    assert_eq!(
        planned(&changes),
        [
            "download zellij",
            "remove micro",
            "add zellij",
            "build micro-git",
            "install micro-git"
        ]
    );
}

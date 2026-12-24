mod needs;
mod room;
mod services;

use toolbox_plan::{PackageName, Toggle};
use toolbox_state::aur::AurRoute;
use toolbox_state::packages::{InstallReason, InstalledRivals, OfferedLinks, PackageGraph};
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use crate::domains::Packages;
use crate::features::packages::aur::{self, AurNames};
use crate::features::packages::queue::{Refusal, toggle};
use crate::test_support::{package, packages};
use crate::testing::features::packages::node;
use crate::{ChangeSet, Snapshot};

fn pair(one: &str, other: &str) -> (PackageName, PackageName) {
    (package(one), package(other))
}

/// ipcalc and netcalc conflict, as do docker and podman-docker, which
/// provides docker. gimp stands beside all.
fn system(installed: &[&str]) -> Snapshot {
    let offered = ["ipcalc", "netcalc", "docker", "podman-docker", "gimp"];
    let pairs = [("ipcalc", "netcalc"), ("docker", "podman-docker")];
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(packages(installed)));
    snapshot.insert(SyncPackages(packages(&offered)));
    snapshot.insert(PackageGraph::default());
    snapshot.insert(OfferedLinks {
        rivals: pairs
            .map(|(one, other)| pair(one, other))
            .into_iter()
            .collect(),
        providers: [("docker".to_owned(), vec![package("podman-docker")])].into(),
        ..OfferedLinks::default()
    });
    snapshot.insert(InstalledRivals(
        pairs
            .into_iter()
            .filter(|(one, other)| installed.contains(one) || installed.contains(other))
            .map(|(one, other)| pair(one, other))
            .collect(),
    ));

    snapshot
}

/// [`system`] with an AUR package that conflicts with `with`.
fn beside_build(installed: &[&str], build: &str, with: &str) -> Snapshot {
    let mut snapshot = system(installed);
    snapshot.insert(AurRoute::Accepted);
    snapshot.insert(AurNames {
        names: packages(&[build]),
        conflicts: [(package(build), vec![package(with)])].into(),
    });

    snapshot
}

#[test]
fn a_package_that_conflicts_with_a_queued_one_is_refused() {
    let snapshot = system(&[]);
    let mut changes = ChangeSet::default();
    toggle(&package("ipcalc"), Toggle::On, &snapshot, &mut changes).unwrap();
    toggle(&package("gimp"), Toggle::On, &snapshot, &mut changes).unwrap();

    assert_eq!(
        toggle(&package("netcalc"), Toggle::On, &snapshot, &mut changes),
        Err(Refusal::ConflictsQueued.of(&package("ipcalc")))
    );
    assert_eq!(changes.len(), 2);

    toggle(&package("ipcalc"), Toggle::Off, &snapshot, &mut changes).unwrap();
    toggle(&package("netcalc"), Toggle::On, &snapshot, &mut changes).unwrap();
}

/// The removal runs before the install, so both in one apply are a swap.
#[test]
fn an_installed_package_conflicts_until_its_removal_is_queued() {
    let snapshot = system(&["ipcalc"]);
    let mut changes = ChangeSet::default();
    let (ipcalc, netcalc) = pair("ipcalc", "netcalc");

    assert_eq!(
        toggle(&netcalc, Toggle::On, &snapshot, &mut changes),
        Err(Refusal::Conflicts.of(&ipcalc))
    );

    toggle(&ipcalc, Toggle::Off, &snapshot, &mut changes).unwrap();
    toggle(&netcalc, Toggle::On, &snapshot, &mut changes).unwrap();

    assert_eq!(
        toggle(&ipcalc, Toggle::On, &snapshot, &mut changes),
        Err(Refusal::MakesRoom.of(&netcalc))
    );
    assert_eq!(changes.len(), 2);
}

/// pacman removes the dependency with the package that pulled it in, so it
/// is out of the way by then.
#[test]
fn a_rival_that_goes_along_with_a_removal_makes_room_too() {
    let mut snapshot = system(&["ipcalc", "tools"]);
    snapshot.insert(PackageGraph(vec![
        node("ipcalc", InstallReason::Dependency, &[]),
        node("tools", InstallReason::Explicit, &["ipcalc"]),
    ]));

    let mut changes = ChangeSet::default();
    toggle(&package("tools"), Toggle::Off, &snapshot, &mut changes).unwrap();
    toggle(&package("netcalc"), Toggle::On, &snapshot, &mut changes).unwrap();

    assert_eq!(
        toggle(&package("tools"), Toggle::On, &snapshot, &mut changes),
        Err(Refusal::MakesRoom.of(&package("netcalc")))
    );
}

#[test]
fn a_build_and_a_repository_package_that_conflict_are_refused_in_either_order() {
    let snapshot = beside_build(&[], "gimp-git", "gimp");
    let (gimp, git) = pair("gimp", "gimp-git");

    let mut changes = ChangeSet::default();
    toggle(&gimp, Toggle::On, &snapshot, &mut changes).unwrap();
    assert_eq!(
        aur::toggle(&git, Toggle::On, &snapshot, &mut changes),
        Err(Refusal::ConflictsQueued.of(&gimp))
    );
    assert_eq!(
        aur::may_build(&git, &snapshot, &changes),
        Err(Refusal::ConflictsQueued.of(&gimp))
    );

    let mut build_first = ChangeSet::default();
    aur::toggle(&git, Toggle::On, &snapshot, &mut build_first).unwrap();
    assert_eq!(
        toggle(&gimp, Toggle::On, &snapshot, &mut build_first),
        Err(Refusal::ConflictsQueued.of(&git))
    );
}

#[test]
fn a_build_conflicts_with_what_provides_the_name_it_lists() {
    let snapshot = beside_build(&[], "docker-edge-bin", "docker");
    let mut changes = ChangeSet::default();
    let podman = package("podman-docker");
    toggle(&podman, Toggle::On, &snapshot, &mut changes).unwrap();

    assert_eq!(
        aur::toggle(
            &package("docker-edge-bin"),
            Toggle::On,
            &snapshot,
            &mut changes
        ),
        Err(Refusal::ConflictsQueued.of(&podman))
    );
}

/// Paru shows the conflict and asks, so its build is not refused.
#[test]
fn paru_asks_about_the_conflicts_of_its_own_builds() {
    let mut snapshot = beside_build(&["ipcalc"], "gimp-git", "gimp");
    snapshot.insert(AurRoute::Refused(toolbox_state::aur::RouteKind::Shared));

    let mut changes = ChangeSet::default();
    toggle(&package("gimp"), Toggle::On, &snapshot, &mut changes).unwrap();
    aur::toggle(&package("gimp-git"), Toggle::On, &snapshot, &mut changes).unwrap();

    assert_eq!(changes.len(), 2);
}

#[test]
fn one_package_is_not_taken_from_the_aur_and_a_repository_at_once() {
    let snapshot = beside_build(&[], "gimp-git", "gimp");
    let gimp = package("gimp");

    let mut changes = ChangeSet::default();
    toggle(&gimp, Toggle::On, &snapshot, &mut changes).unwrap();
    assert_eq!(
        aur::toggle(&gimp, Toggle::On, &snapshot, &mut changes),
        Err(Refusal::Twice.of(&gimp))
    );

    let mut build_first = ChangeSet::default();
    aur::toggle(&gimp, Toggle::On, &snapshot, &mut build_first).unwrap();
    assert_eq!(
        toggle(&gimp, Toggle::On, &snapshot, &mut build_first),
        Err(Refusal::Twice.of(&gimp))
    );
}

/// A restored queue may hold a pair, which must not block the clicks beside it.
#[test]
fn a_pair_the_queue_holds_already_refuses_no_other_click() {
    let snapshot = system(&[]);
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("ipcalc"), Toggle::On, &snapshot);
    changes.want::<Packages>(package("netcalc"), Toggle::On, &snapshot);

    toggle(&package("gimp"), Toggle::On, &snapshot, &mut changes).unwrap();
    toggle(&package("ipcalc"), Toggle::Off, &snapshot, &mut changes).unwrap();

    assert_eq!(changes.len(), 2);
}

//! acpid is installed and brings acpid.service.

use toolbox_plan::{Toggle, UnitScope};
use toolbox_state::aur::AurRoute;
use toolbox_state::packages::{PackageGraph, UnitOwners};
use toolbox_state::parts::{EnabledUnits, InstalledPackages, SyncPackages};
use toolbox_state::services::UnitMask;

use crate::domains::SystemUnits;
use crate::features::Refused;
use crate::features::packages::aur::{self, AurNames};
use crate::features::packages::queue::{self, Refusal};
use crate::features::services::{self, UnitNow, UnitWish, WishRefusal};
use crate::features::toggles::Subject;
use crate::test_support::{commands, package, packages, unit};
use crate::{ChangeSet, Snapshot, plan};

fn system() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(packages(&["acpid"])));
    snapshot.insert(SyncPackages(packages(&["acpid"])));
    snapshot.insert(PackageGraph::default());
    snapshot.insert(EnabledUnits::default());
    snapshot.insert(UnitOwners {
        system: [(unit("acpid.service"), package("acpid"))].into(),
        ..UnitOwners::default()
    });

    snapshot
}

fn at_boot(name: &str, on: Toggle, changes: &mut ChangeSet) -> Result<(), WishRefusal> {
    let now = UnitNow {
        scope: UnitScope::System,
        name: unit(name),
        mask: UnitMask::Off,
        own_file: false,
    };

    services::queue(changes, now, UnitWish::AtBoot(on), &system())
}

#[test]
fn a_service_is_not_switched_on_while_its_package_waits_for_removal() {
    let mut changes = ChangeSet::default();
    queue::toggle(&package("acpid"), Toggle::Off, &system(), &mut changes).unwrap();

    assert_eq!(
        at_boot("acpid.service", Toggle::On, &mut changes),
        Err(WishRefusal::Package(
            Refusal::OwnerLeaving.of(&package("acpid"))
        ))
    );
    assert_eq!(changes.len(), 1);

    at_boot("sshd.service", Toggle::On, &mut changes).unwrap();
}

#[test]
fn a_package_stays_while_its_service_waits_to_start_at_boot() {
    let mut changes = ChangeSet::default();
    at_boot("acpid.service", Toggle::On, &mut changes).unwrap();

    assert_eq!(
        queue::toggle(&package("acpid"), Toggle::Off, &system(), &mut changes),
        Err(Refused::new(
            Refusal::ServiceQueued,
            Subject::Unit(unit("acpid.service"))
        ))
    );

    at_boot("acpid.service", Toggle::Off, &mut changes).unwrap();
    assert!(
        changes
            .wish::<SystemUnits>(&unit("acpid.service"))
            .is_none()
    );
    queue::toggle(&package("acpid"), Toggle::Off, &system(), &mut changes).unwrap();
}

/// [`system`] with the unit switched on.
fn started() -> Snapshot {
    let mut snapshot = system();
    snapshot.insert(EnabledUnits([unit("acpid.service")].into()));
    snapshot
}

#[test]
fn a_removal_switches_the_services_of_the_package_off_and_takes_them_back() {
    let snapshot = started();
    let acpid = package("acpid");
    let mut changes = ChangeSet::default();
    queue::toggle(&acpid, Toggle::Off, &snapshot, &mut changes).unwrap();

    assert_eq!(
        commands(&plan(&changes)),
        [
            "systemctl disable --now -- acpid.service",
            "pacman -Rns --noconfirm -- acpid"
        ]
    );

    queue::toggle(&acpid, Toggle::On, &snapshot, &mut changes).unwrap();
    assert!(changes.is_empty());
}

/// Switching the display manager off would end the session in the middle
/// of the run.
#[test]
fn a_service_the_session_lives_on_is_not_stopped_by_a_removal() {
    let mut snapshot = system();
    snapshot.insert(EnabledUnits([unit("sddm.service")].into()));
    snapshot.insert(UnitOwners {
        system: [(unit("sddm.service"), package("acpid"))].into(),
        ..UnitOwners::default()
    });

    let mut changes = ChangeSet::default();
    queue::toggle(&package("acpid"), Toggle::Off, &snapshot, &mut changes).unwrap();

    assert_eq!(changes.len(), 1);
}

/// The other version of the package brings the same service.
#[test]
fn a_swap_leaves_the_service_on() {
    let (acpid, git) = (package("acpid"), package("acpid-git"));
    let mut snapshot = started();
    snapshot.insert(AurRoute::Accepted);
    snapshot.insert(AurNames {
        names: packages(&["acpid-git"]),
        conflicts: [(git.clone(), vec![acpid.clone()])].into(),
    });

    let mut changes = ChangeSet::default();
    queue::toggle(&acpid, Toggle::Off, &snapshot, &mut changes).unwrap();
    aur::toggle(&git, Toggle::On, &snapshot, &mut changes).unwrap();
    assert_eq!(changes.len(), 2);
    assert!(
        changes
            .wish::<SystemUnits>(&unit("acpid.service"))
            .is_none()
    );

    aur::toggle(&git, Toggle::Off, &snapshot, &mut changes).unwrap();
    assert_eq!(
        changes.wish::<SystemUnits>(&unit("acpid.service")),
        Some(&Toggle::Off)
    );
}

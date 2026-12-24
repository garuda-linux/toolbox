//! `queue add packages` over a queue that waits for the opposite.

use toolbox_cli::Exit;
use toolbox_core::ChangeSet;
use toolbox_core::domains::{AurPackages, Packages};
use toolbox_core::features::packages::aur;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::packages::OfferedLinks;
use toolbox_state::parts::SyncPackages;
use toolbox_state::testing::aur::refused_route;

use super::super::change_onto;
use super::{name, snapshot};
use crate::change::Refused;

fn args(text: &str) -> Vec<PackageName> {
    super::args(text).packages
}

fn queue(asked: &str, want: Toggle) -> ChangeSet {
    let mut changes = ChangeSet::default();
    change_onto(&args(asked), want, &snapshot(), &mut changes).unwrap();
    assert!(!changes.is_empty());
    changes
}

#[test]
fn an_install_takes_the_queued_removal_back() {
    let mut changes = queue("gimp", Toggle::Off);

    change_onto(&args("gimp"), Toggle::On, &snapshot(), &mut changes).unwrap();

    assert!(changes.is_empty());
}

#[test]
fn a_removal_takes_the_queued_install_back() {
    let mut changes = queue("inkscape", Toggle::On);

    change_onto(&args("inkscape"), Toggle::Off, &snapshot(), &mut changes).unwrap();

    assert!(changes.is_empty());
}

#[test]
fn a_removal_takes_the_queued_aur_build_back() {
    let mut system = snapshot();
    system.insert(refused_route());
    let mut changes = ChangeSet::default();
    aur::toggle(&name("paru-bin"), Toggle::On, &system, &mut changes).unwrap();
    assert!(changes.wish::<AurPackages>(&name("paru-bin")).is_some());

    change_onto(&args("paru-bin"), Toggle::Off, &system, &mut changes).unwrap();

    assert!(changes.is_empty());
}

#[test]
fn a_package_that_conflicts_with_a_queued_one_names_it() {
    let mut system = snapshot();
    system.insert(SyncPackages([name("ipcalc"), name("netcalc")].into()));
    system.insert(OfferedLinks {
        rivals: core::iter::once((name("ipcalc"), name("netcalc"))).collect(),
        ..OfferedLinks::default()
    });

    let mut changes = ChangeSet::default();
    change_onto(&args("ipcalc"), Toggle::On, &system, &mut changes).unwrap();
    let refused = change_onto(&args("netcalc"), Toggle::On, &system, &mut changes).unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert_eq!(
        refused.message(),
        "netcalc conflicts with ipcalc, which is to be installed as well. Leave one of them out."
    );
}

#[test]
fn what_the_queue_does_not_touch_is_nothing_to_do() {
    let mut changes = queue("gimp", Toggle::Off);

    let refused = change_onto(&args("krita"), Toggle::On, &snapshot(), &mut changes);

    assert!(
        matches!(refused, Err(Refused::NothingToDo(_))),
        "{refused:?}"
    );
    assert_eq!(changes.wish::<Packages>(&name("gimp")), Some(&Toggle::Off));
}

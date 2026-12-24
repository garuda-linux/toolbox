use toolbox_core::ChangeSet;
use toolbox_core::features::packages::aur::toggle;
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;

use super::{Aur, install_onto, name, snapshot};

#[test]
fn an_aur_install_takes_the_queued_removal_back() {
    let mut system = snapshot();
    system.insert(toolbox_state::packages::PackageGraph::default());
    let mut changes = ChangeSet::default();
    toggle(&name("paru-bin"), Toggle::Off, &system, &mut changes).unwrap();
    assert_eq!(changes.len(), 1);

    install_onto(&[name("paru-bin")], &Aur(None), &system, &mut changes).unwrap();

    assert!(changes.is_empty());
}

#[test]
fn an_aur_install_with_the_installed_packages_unread_says_so() {
    let mut changes = ChangeSet::default();

    let refused = install_onto(
        &[name("paru-bin")],
        &Aur(None),
        &Snapshot::default(),
        &mut changes,
    )
    .unwrap_err();

    assert_eq!(
        refused.message(),
        "not available: pacman's databases could not be read"
    );
}

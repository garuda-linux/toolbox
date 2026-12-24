use std::collections::BTreeSet;

use toolbox_plan::{Protection, Toggle};
use toolbox_state::packages::{InstallReason, LocalNode, PackageGraph};
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::{Refusal, toggle};
use crate::domains::Packages;
use crate::features::RefusalText;
use crate::test_support::package;
use crate::testing::features::packages::node;
use crate::{ChangeSet, Snapshot};

fn explicit(text: &str, depends: &[&str]) -> LocalNode {
    node(text, InstallReason::Explicit, depends)
}

/// gimp installed, inkscape offered, paru installed from elsewhere. The
/// graph is read and takes nothing along.
fn snapshot() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(BTreeSet::from([
        package("gimp"),
        package("paru"),
    ])));
    snapshot.insert(SyncPackages(BTreeSet::from([
        package("gimp"),
        package("inkscape"),
    ])));
    snapshot.insert(PackageGraph::default());
    snapshot
}

#[test]
fn an_offered_package_is_queued_for_install() {
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(&package("inkscape"), Toggle::On, &snapshot(), &mut changes),
        Ok(())
    );
    assert_eq!(
        changes.wish::<Packages>(&package("inkscape")),
        Some(&Toggle::On)
    );
}

#[test]
fn an_installed_package_foreign_or_not_is_queued_for_removal() {
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(&package("paru"), Toggle::Off, &snapshot(), &mut changes),
        Ok(())
    );
    assert_eq!(
        changes.wish::<Packages>(&package("paru")),
        Some(&Toggle::Off)
    );
}

#[test]
fn a_second_click_takes_the_wish_back() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(&package("gimp"), Toggle::Off, &snapshot, &mut changes),
        Ok(())
    );
    assert_eq!(
        toggle(&package("gimp"), Toggle::On, &snapshot, &mut changes),
        Ok(())
    );
    assert_eq!(changes.queued_iter::<Packages>().count(), 0);
}

#[test]
fn a_package_no_repository_offers_cannot_be_installed() {
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(&package("nothing"), Toggle::On, &snapshot(), &mut changes),
        Err(Refusal::NotOffered.of(&package("nothing")))
    );
    assert_eq!(changes.queued_iter::<Packages>().count(), 0);
}

#[test]
fn without_the_databases_nothing_is_queued() {
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(
            &package("gimp"),
            Toggle::Off,
            &Snapshot::default(),
            &mut changes
        ),
        Err(Refusal::Unread.of(&package("gimp")))
    );
}

#[test]
fn every_refusal_has_a_code() {
    assert_eq!(
        [
            Refusal::NotOffered,
            Refusal::Unread,
            Refusal::RunningKernel,
            Refusal::RunningUnknown,
            Refusal::LastKernel,
        ]
        .map(RefusalText::code),
        [
            "not-offered",
            "unread",
            "running-kernel",
            "running-unknown",
            "last-kernel"
        ]
    );
}

/// The Kernels page keeps the running kernel, so Packages does too.
#[test]
fn the_running_kernel_is_not_queued_for_removal() {
    let mut snapshot = snapshot();
    let names = ["linux", "linux-headers"];
    snapshot.insert(toolbox_state::kernels::LinuxPackages {
        sync: Vec::new(),
        local: names
            .iter()
            .map(|kernel| toolbox_state::kernels::LocalPackage {
                name: package(kernel),
                version: "6.14.0-4".to_owned(),
                description: toolbox_text::plain(""),
            })
            .collect(),
    });
    snapshot.insert(toolbox_state::kernels::RunningKernel {
        release: toolbox_plan::KernelRelease::new("6.14.0-4-arch").unwrap(),
        package: Some(package("linux")),
    });
    let mut installed = snapshot.part::<InstalledPackages>().unwrap().0.clone();
    installed.extend(names.map(package));
    snapshot.insert(InstalledPackages(installed));
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(&package("linux"), Toggle::Off, &snapshot, &mut changes),
        Err(Refusal::RunningKernel.of(&package("linux")))
    );
    assert_eq!(changes.wish::<Packages>(&package("linux")), None);
}

#[test]
fn a_protected_package_is_not_queued_for_removal() {
    let mut snapshot = snapshot();
    let mut installed = snapshot.part::<InstalledPackages>().unwrap().0.clone();
    installed.insert(package("sddm"));
    snapshot.insert(InstalledPackages(installed));
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(&package("sddm"), Toggle::Off, &snapshot, &mut changes),
        Err(Refusal::Protected(Protection::Desktop).of(&package("sddm")))
    );
    assert!(changes.is_empty());
}

/// Each removal alone keeps `systemd-libs`, the queued one plus the new
/// one would take it along.
#[test]
fn a_removal_is_checked_together_with_the_queued_ones() {
    let mut snapshot = snapshot();
    snapshot.insert(InstalledPackages(BTreeSet::from([
        package("app-a"),
        package("app-b"),
        package("systemd-libs"),
    ])));
    snapshot.insert(PackageGraph(vec![
        explicit("app-a", &["systemd-libs"]),
        explicit("app-b", &["systemd-libs"]),
        node("systemd-libs", InstallReason::Dependency, &[]),
    ]));
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(&package("app-a"), Toggle::Off, &snapshot, &mut changes),
        Ok(())
    );
    assert_eq!(
        toggle(&package("app-b"), Toggle::Off, &snapshot, &mut changes),
        Err(Refusal::TakesAlong(Protection::Boot).of(&package("systemd-libs")))
    );
    assert_eq!(changes.wish::<Packages>(&package("app-b")), None);
}

#[test]
fn without_the_dependency_graph_nothing_is_removed() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(BTreeSet::from([package("gimp")])));
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(&package("gimp"), Toggle::Off, &snapshot, &mut changes),
        Err(Refusal::Unread.of(&package("gimp")))
    );
}

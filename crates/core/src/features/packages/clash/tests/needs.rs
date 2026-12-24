//! figlet-fonts needs figlet, toys pulls figlet-fonts in, and art needs
//! what figlet or toilet provides.

use core::iter;

use toolbox_plan::Toggle;
use toolbox_state::packages::{
    InstallReason, InstalledRivals, LocalNode, OfferedLinks, PackageGraph,
};
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use crate::features::Refused;
use crate::features::packages::queue::{Refusal, toggle};
use crate::features::toggles::Subject;
use crate::test_support::{package, packages};
use crate::testing::features::packages::node;
use crate::{ChangeSet, Snapshot};

fn system(installed: &[&str]) -> Snapshot {
    let needs = [
        ("figlet", vec![]),
        ("toilet", vec![]),
        ("figlet-fonts", vec!["figlet"]),
        ("toys", vec!["figlet-fonts"]),
        ("art", vec!["banner"]),
    ];

    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(packages(installed)));
    snapshot.insert(SyncPackages(
        needs.iter().map(|(name, _)| package(name)).collect(),
    ));
    snapshot.insert(PackageGraph(
        installed
            .iter()
            .map(|name| LocalNode {
                name: package(name),
                depends: Vec::new(),
                provides: vec!["banner=2".to_owned()],
                optional: Vec::new(),
                reason: InstallReason::Explicit,
            })
            .collect(),
    ));
    snapshot.insert(OfferedLinks {
        needs: needs
            .into_iter()
            .map(|(name, needs)| {
                let needs = needs.into_iter().map(str::to_owned).collect();
                (package(name), needs)
            })
            .collect(),
        providers: [(
            "banner".to_owned(),
            vec![package("figlet"), package("toilet")],
        )]
        .into(),
        ..OfferedLinks::default()
    });

    snapshot
}

#[test]
fn an_install_and_the_removal_of_what_it_needs_are_refused_in_either_order() {
    let snapshot = system(&["figlet"]);
    let (figlet, fonts) = (package("figlet"), package("figlet-fonts"));

    let mut changes = ChangeSet::default();
    toggle(&figlet, Toggle::Off, &snapshot, &mut changes).unwrap();
    assert_eq!(
        toggle(&fonts, Toggle::On, &snapshot, &mut changes),
        Err(Refusal::NeedsLeaving.of(&figlet))
    );

    let mut install_first = ChangeSet::default();
    toggle(&fonts, Toggle::On, &snapshot, &mut install_first).unwrap();
    assert_eq!(
        toggle(&figlet, Toggle::Off, &snapshot, &mut install_first),
        Err(Refusal::NeededBy.of(&fonts))
    );
    assert_eq!(install_first.len(), 1);
}

#[test]
fn a_dependency_of_a_dependency_counts_too() {
    let snapshot = system(&["figlet"]);
    let mut changes = ChangeSet::default();
    toggle(&package("toys"), Toggle::On, &snapshot, &mut changes).unwrap();

    assert_eq!(
        toggle(&package("figlet"), Toggle::Off, &snapshot, &mut changes),
        Err(Refusal::NeededBy.of(&package("toys")))
    );
}

/// toilet stays and provides what art needs, so pacman pulls nothing in.
#[test]
fn a_need_something_else_meets_keeps_no_package() {
    let snapshot = system(&["figlet", "toilet"]);
    let mut changes = ChangeSet::default();
    toggle(&package("art"), Toggle::On, &snapshot, &mut changes).unwrap();
    toggle(&package("figlet"), Toggle::Off, &snapshot, &mut changes).unwrap();

    assert_eq!(
        toggle(&package("toilet"), Toggle::Off, &snapshot, &mut changes),
        Err(Refusal::NeededBy.of(&package("art")))
    );
}

/// pacman takes figlet for the name both provide, so toilet goes for good.
#[test]
fn a_need_pacman_meets_with_another_package_is_no_contradiction() {
    let snapshot = system(&["toilet"]);
    let mut changes = ChangeSet::default();
    toggle(&package("toilet"), Toggle::Off, &snapshot, &mut changes).unwrap();
    toggle(&package("art"), Toggle::On, &snapshot, &mut changes).unwrap();

    assert_eq!(changes.len(), 2);
}

/// sound pulls the server in, which conflicts with the installed relay. The
/// queue removes the bundle, and desk keeps the relay.
fn sounds(relay_needed: bool) -> Snapshot {
    let desk = if relay_needed { &["relay"][..] } else { &[] };
    let names = ["bundle", "relay", "desk"];

    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(packages(&names)));
    snapshot.insert(SyncPackages(packages(&["sound", "server"])));
    snapshot.insert(PackageGraph(vec![
        node("bundle", InstallReason::Explicit, &["relay"]),
        node("relay", InstallReason::Dependency, &[]),
        node("desk", InstallReason::Explicit, desk),
    ]));
    snapshot.insert(OfferedLinks {
        needs: [
            (package("sound"), vec!["server".to_owned()]),
            (package("server"), Vec::new()),
        ]
        .into(),
        ..OfferedLinks::default()
    });
    snapshot.insert(InstalledRivals(
        iter::once((package("server"), package("relay"))).collect(),
    ));

    snapshot
}

/// As the switch from `PipeWire` to `PulseAudio` on Plasma, where
/// `plasma-pa` keeps `pipewire-pulse`.
#[test]
fn a_swap_whose_dependency_conflicts_with_what_stays_is_refused() {
    let snapshot = sounds(true);
    let mut changes = ChangeSet::default();
    toggle(&package("bundle"), Toggle::Off, &snapshot, &mut changes).unwrap();

    assert_eq!(
        toggle(&package("sound"), Toggle::On, &snapshot, &mut changes),
        Err(Refused::new(
            Refusal::NeedsConflicting,
            Subject::pair(&package("server"), &package("relay"))
        ))
    );
    assert_eq!(changes.len(), 1);
}

#[test]
fn a_swap_whose_dependency_conflicts_with_what_goes_along_is_queued() {
    let snapshot = sounds(false);
    let (bundle, sound) = (package("bundle"), package("sound"));
    let mut changes = ChangeSet::default();
    toggle(&bundle, Toggle::Off, &snapshot, &mut changes).unwrap();
    toggle(&sound, Toggle::On, &snapshot, &mut changes).unwrap();

    assert_eq!(
        toggle(&bundle, Toggle::On, &snapshot, &mut changes),
        Err(Refusal::MakesRoom.of(&sound))
    );
    assert_eq!(changes.len(), 2);
}

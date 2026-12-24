//! Switches whose packages conflict with others.

use toolbox_catalog::ToggleCatalog;
use toolbox_plan::Toggle;
use toolbox_state::aur::AurRoute;
use toolbox_state::packages::{InstalledRivals, OfferedLinks, PackageGraph};

use super::super::{Refusal, Subject};
use super::{catalog, snapshot, toggle};
use crate::domains::Packages;
use crate::features::Refused;
use crate::features::packages::aur::{self, AurNames};
use crate::features::packages::queue::Refusal as PackageRefusal;
use crate::test_support::package;
use crate::{ChangeSet, Snapshot};

const PAIRS: &str = r#"
[[section]]
id = "pairs"
title = "Pairs"
icon = "x"

[[section.entry]]
id = "pipewire"
title = "PipeWire"
description = "P"
check = { package = "pipewire-support" }
conflicts = ["pulseaudio"]

[[section.entry]]
id = "pulseaudio"
title = "PulseAudio"
description = "P"
check = { package = "pulseaudio-support" }
conflicts = ["pipewire"]

[[section.entry]]
id = "wine-staging"
title = "WINE Staging"
description = "W"
check = { package = "wine-staging" }

[[section.entry]]
id = "libreoffice"
title = "LibreOffice Fresh"
description = "L"
check = { package = "libreoffice-fresh" }
"#;

#[test]
fn a_removal_that_makes_room_for_a_build_is_not_taken_back_alone() {
    let (docker, rival) = (package("docker"), package("docker-edge-bin"));
    let mut system = snapshot(&["docker"], &[], &[]);
    system.insert(PackageGraph::default());
    system.insert(AurRoute::Accepted);
    system.insert(AurNames {
        names: [rival.clone()].into(),
        conflicts: [(rival.clone(), vec![docker.clone()])].into(),
    });

    let mut changes = ChangeSet::default();
    toggle(&catalog(), "docker", Toggle::Off, &system, &mut changes).unwrap();
    aur::toggle(&rival, Toggle::On, &system, &mut changes).unwrap();

    assert_eq!(
        toggle(&catalog(), "docker", Toggle::On, &system, &mut changes),
        Err(Refused::new(
            Refusal::Package(PackageRefusal::MakesRoom),
            Subject::Package(rival.clone())
        ))
    );
    assert_eq!(changes.wish::<Packages>(&docker), Some(&Toggle::Off));

    aur::toggle(&rival, Toggle::Off, &system, &mut changes).unwrap();
    toggle(&catalog(), "docker", Toggle::On, &system, &mut changes).unwrap();

    assert!(changes.is_empty());
}

fn pairs() -> Snapshot {
    let pair = |one: &str, other: &str| (package(one), package(other));
    let mut system = snapshot(&["pipewire-support", "wine"], &[], &[]);
    system.insert(PackageGraph::default());
    system.insert(OfferedLinks {
        rivals: [
            pair("pipewire-support", "pulseaudio-support"),
            pair("libreoffice-fresh", "libreoffice-still"),
        ]
        .into_iter()
        .collect(),
        ..OfferedLinks::default()
    });
    system.insert(InstalledRivals(
        [
            pair("pipewire-support", "pulseaudio-support"),
            pair("wine", "wine-staging"),
        ]
        .into_iter()
        .collect(),
    ));

    system
}

/// The switch removes the other package itself, so it is not in the way.
#[test]
fn a_switch_that_swaps_two_packages_is_not_refused() {
    let catalog = ToggleCatalog::parse(PAIRS, "components.toml").unwrap();
    let mut changes = ChangeSet::default();
    toggle(&catalog, "pulseaudio", Toggle::On, &pairs(), &mut changes).unwrap();

    assert_eq!(
        changes.wish::<Packages>(&package("pipewire-support")),
        Some(&Toggle::Off)
    );

    toggle(&catalog, "pipewire", Toggle::On, &pairs(), &mut changes).unwrap();
    assert!(changes.is_empty());
}

#[test]
fn a_switch_names_the_installed_or_queued_package_in_its_way() {
    let catalog = ToggleCatalog::parse(PAIRS, "components.toml").unwrap();
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(&catalog, "wine-staging", Toggle::On, &pairs(), &mut changes),
        Err(Refused::new(
            Refusal::Package(PackageRefusal::Conflicts),
            Subject::Package(package("wine"))
        ))
    );

    let still = package("libreoffice-still");
    changes.want::<Packages>(still.clone(), Toggle::On, &pairs());
    assert_eq!(
        toggle(&catalog, "libreoffice", Toggle::On, &pairs(), &mut changes),
        Err(Refused::new(
            Refusal::Package(PackageRefusal::ConflictsQueued),
            Subject::Package(still)
        ))
    );
    assert_eq!(changes.len(), 1);
}

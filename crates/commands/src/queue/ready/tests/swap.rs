use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use toolbox_core::domains::{AurPackages, AurWish, Packages};
use toolbox_core::features::packages::aur::AurNames;
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, plan};
use toolbox_plan::Toggle;
use toolbox_state::parts::InstalledPackages;
use toolbox_state::testing::aur::order::OCTOPI_GIT_STDOUT;
use toolbox_system::testing::aur_orders::FakeAurOrders;

use super::super::prepared;
use super::{Reads, package, system};

#[test]
fn the_package_a_build_replaces_stays_until_the_build_is_done() {
    let (octopi, git) = (package("octopi"), package("octopi-git"));
    let reads = Reads {
        names: Some(Arc::new(AurNames {
            names: BTreeSet::from([git.clone()]),
            conflicts: BTreeMap::from([(git.clone(), vec![octopi.clone()])]),
        })),
        ..Reads::default()
    };

    let mut system = system();
    system.insert(InstalledPackages(BTreeSet::from([octopi.clone()])));
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(octopi, Toggle::Off, &system);
    changes.want::<AurPackages>(git, AurWish::Waiting, &system);

    let source = FakeAurOrders::new(vec![("octopi-git", Ok(OCTOPI_GIT_STDOUT))]);
    prepared(&mut changes, (&system, &reads), false, Ok(()), &source).unwrap();

    let labels: Vec<&str> = plan(&changes)
        .steps()
        .iter()
        .map(|step| step.action.label())
        .collect();

    let removal = "Remove the packages a build replaces";

    let place = labels.iter().position(|label| *label == removal).unwrap();

    assert_eq!(labels.get(place + 1), Some(&"Install the built packages"));
    assert!(!labels.contains(&"Remove packages"), "{labels:?}");
}

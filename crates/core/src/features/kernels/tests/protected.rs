//! A kernel removal meets the rules of every package removal too.

use toolbox_plan::{Protection, Toggle};
use toolbox_state::packages::{InstallReason, PackageGraph};

use super::super::{Listed, Refusal, toggle};
use super::{named, sample};
use crate::ChangeSet;
use crate::features::Refused;
use crate::features::packages::queue;
use crate::features::toggles::Subject;
use crate::test_support::package;
use crate::testing::features::packages::node;

/// `linux-lts` alone pulled in `efibootmgr`.
#[test]
fn a_kernel_that_takes_a_protected_package_along_stays() {
    let (kernels, mut snapshot) = sample();
    snapshot.insert(PackageGraph(vec![
        node("linux", InstallReason::Explicit, &[]),
        node("linux-headers", InstallReason::Explicit, &[]),
        node("linux-lts", InstallReason::Explicit, &["efibootmgr"]),
        node("efibootmgr", InstallReason::Dependency, &[]),
    ]));
    let listed = Listed {
        kernels: &kernels,
        running: Some(named(&kernels, "linux")),
    };

    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle(
            named(&kernels, "linux-lts"),
            Toggle::Off,
            listed,
            &mut changes,
            &snapshot
        ),
        Err(Refused::new(
            Refusal::Package(queue::Refusal::TakesAlong(Protection::Boot)),
            Subject::Package(package("efibootmgr"))
        ))
    );
    assert!(changes.is_empty());
}

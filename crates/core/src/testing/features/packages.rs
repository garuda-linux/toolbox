pub mod mirror;

use std::collections::BTreeSet;

use toolbox_plan::{PackageName, Toggle};
use toolbox_state::aur::AurRoute;
use toolbox_state::packages::{InstallReason, LocalNode, PackageGraph};
use toolbox_state::parts::InstalledPackages;

use crate::domains::Packages;
use crate::features::packages::aur::AurNames;
use crate::{ChangeSet, Snapshot};

/// An installed package that needs `depends`.
pub fn node(name: &str, reason: InstallReason, depends: &[&str]) -> LocalNode {
    LocalNode {
        name: PackageName::new(name).unwrap(),
        depends: depends.iter().map(|&needed| needed.to_owned()).collect(),
        provides: Vec::new(),
        optional: Vec::new(),
        reason,
    }
}

/// The queue with an install of each of `names`.
pub fn installing(names: &[&str]) -> ChangeSet {
    let mut changes = ChangeSet::default();
    for name in names {
        changes.want::<Packages>(name.parse().unwrap(), Toggle::On, &Snapshot::default());
    }

    changes
}

/// A system with paru, whose AUR installs take `route`.
pub fn with_paru(route: AurRoute) -> Snapshot {
    let mut snapshot = Snapshot::default();
    let paru = PackageName::new("paru").unwrap();
    snapshot.insert(InstalledPackages(BTreeSet::from([paru])));
    snapshot.insert(PackageGraph::default());
    snapshot.insert(route);
    snapshot.insert(AurNames::default());
    snapshot
}

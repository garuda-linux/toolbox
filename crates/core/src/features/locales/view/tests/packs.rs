use toolbox_plan::Toggle;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::super::{packs_known, toggle_pack};
use super::snapshot;
use crate::test_support::{package, packages};
use crate::{ChangeSet, Snapshot};

#[test]
fn packs_are_known_once_both_package_lists_are() {
    let mut snapshot = Snapshot::default();
    assert!(!packs_known(&snapshot));

    snapshot.insert(SyncPackages(packages(&["firefox-i18n-de"])));
    assert!(
        !packs_known(&snapshot),
        "the installed packages are missing"
    );

    let mut installed_only = Snapshot::default();
    installed_only.insert(InstalledPackages(packages(&["firefox"])));
    assert!(!packs_known(&installed_only), "the sync lists are missing");

    snapshot.insert(InstalledPackages(packages(&["firefox"])));
    assert!(packs_known(&snapshot), "no enabled locale is needed");
}

/// `hunspell-en_us` alone pulled in `efibootmgr`, so the pack stays.
#[test]
fn a_pack_removal_meets_the_package_rules() {
    use toolbox_plan::Protection;
    use toolbox_state::packages::{InstallReason, LocalNode, PackageGraph};

    use crate::features::Refused;
    use crate::features::locales::Refusal;
    use crate::features::packages::queue;
    use crate::features::toggles::Subject;

    let mut snapshot = snapshot();
    snapshot.insert(PackageGraph(vec![
        LocalNode {
            name: package("hunspell-en_us"),
            depends: vec!["efibootmgr".to_owned()],
            provides: Vec::new(),
            optional: Vec::new(),
            reason: InstallReason::Explicit,
        },
        LocalNode {
            name: package("efibootmgr"),
            depends: Vec::new(),
            provides: Vec::new(),
            optional: Vec::new(),
            reason: InstallReason::Dependency,
        },
    ]));
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle_pack(
            &package("hunspell-en_us"),
            Toggle::Off,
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

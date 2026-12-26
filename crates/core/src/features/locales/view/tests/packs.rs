use toolbox_plan::Toggle;
use toolbox_state::locales::{EnabledLocales, SupportedLocales};
use toolbox_state::parts::{InstalledPackages, SyncPackages};
use toolbox_state::probes::{FailedProbes, Probe};

use super::super::{add_missing_packs, pack_rows, packs_known, recheck_packs, toggle_pack};
use super::snapshot;
use crate::domains::{Locales, Packages};
use crate::features::missing::Wait;
use crate::test_support::{count, locale_entry, package, packages};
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

/// `de_AT` comes first by name, and only `de_DE` is enabled.
#[test]
fn an_enabled_locale_names_its_packs_before_a_queued_one() {
    let mut snapshot = snapshot();
    let german = locale_entry("de_DE.UTF-8 UTF-8");
    snapshot.insert(EnabledLocales([german].into()));
    let mut changes = ChangeSet::default();
    let austrian = locale_entry("de_AT.UTF-8 UTF-8");
    changes.want::<Locales>(austrian, Toggle::On, &snapshot);

    let rows = pack_rows(&snapshot, &changes);

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].pack.locale.as_str(), "de_DE.UTF-8");
}

#[test]
fn queue_all_takes_only_the_packs_the_search_lists() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    changes.want::<Locales>(locale_entry("de_DE.UTF-8 UTF-8"), Toggle::On, &snapshot);

    assert_eq!(add_missing_packs("hunspell", &mut changes, &snapshot), 0);
    assert_eq!(add_missing_packs("i18n-de", &mut changes, &snapshot), 1);
    assert_eq!(
        changes.wish::<Packages>(&package("firefox-i18n-en-us")),
        None
    );
    assert_eq!(
        changes.wish::<Packages>(&package("firefox-i18n-de")),
        Some(&Toggle::On)
    );
}

/// Without the sync databases the installed programs still tell a pack from
/// another package.
#[test]
fn a_restored_queue_loses_its_packs_without_the_sync_databases() {
    let mut unsynced = Snapshot::default();
    let installed = snapshot().part::<InstalledPackages>().unwrap().clone();
    let supported = snapshot().part::<SupportedLocales>().unwrap().clone();
    unsynced.insert(installed);
    unsynced.insert(supported);
    unsynced.insert(FailedProbes::default());

    let mut changes = ChangeSet::default();
    for name in ["firefox-de", "htop"] {
        changes.want::<Packages>(package(name), Toggle::On, &unsynced);
    }

    assert_eq!(count(recheck_packs(&mut changes, &unsynced)), Some(1));
    assert_eq!(changes.wish::<Packages>(&package("firefox-de")), None);
    assert_eq!(changes.len(), 1);
}

/// Which languages are enabled is not known then, so none is called unwanted.
#[test]
fn a_restored_pack_goes_as_unread_without_the_enabled_locales() {
    let full = snapshot();
    let mut unread = Snapshot::default();
    unread.insert(full.part::<InstalledPackages>().unwrap().clone());
    unread.insert(full.part::<SyncPackages>().unwrap().clone());
    unread.insert(full.part::<SupportedLocales>().unwrap().clone());

    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("firefox-i18n-de"), Toggle::On, &unread);

    assert!(matches!(
        recheck_packs(&mut changes, &unread),
        Err(Wait::FirstProbe(_))
    ));
    assert_eq!(changes.len(), 1, "the first probe is not over");

    unread.insert(FailedProbes::new([Probe::EnabledLocales]));
    let dropped = recheck_packs(&mut changes, &unread).unwrap();

    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].why.text, Some("changes-why-part-unread"));
    assert!(changes.is_empty());
}

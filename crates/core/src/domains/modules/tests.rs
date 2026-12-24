use toolbox_plan::{KernelModule, Toggle};

use super::ModuleBlacklist;
use crate::domain::Summary;
use crate::test_support::{commands, own_blacklist, restored, views};
use crate::{ChangeSet, Snapshot, SummaryCode, plan};

fn module(name: &str) -> KernelModule {
    KernelModule::new(name).unwrap()
}

#[test]
fn a_wish_the_file_already_fulfils_drops_out() {
    let state = own_blacklist(&["wl"]);
    let mut changes = ChangeSet::default();

    changes.want::<ModuleBlacklist>(module("wl"), Toggle::On, &state);
    changes.want::<ModuleBlacklist>(module("b43"), Toggle::Off, &state);

    assert!(changes.is_empty());
}

#[test]
fn the_dash_spelling_of_a_listed_module_counts_as_listed() {
    let state = own_blacklist(&["mt76_usb"]);
    let mut changes = ChangeSet::default();

    changes.want::<ModuleBlacklist>(module("mt76-usb"), Toggle::On, &state);

    assert!(changes.is_empty());
}

#[test]
fn each_module_is_one_edit_of_the_apps_own_file() {
    let state = own_blacklist(&["wl"]);
    let mut changes = ChangeSet::default();

    changes.want::<ModuleBlacklist>(module("r8169"), Toggle::On, &state);
    changes.want::<ModuleBlacklist>(module("wl"), Toggle::Off, &state);

    assert_eq!(
        commands(&plan(&changes)),
        [
            "add `blacklist r8169` in /etc/modprobe.d/garuda-toolbox-blacklist.conf",
            "remove `blacklist wl` in /etc/modprobe.d/garuda-toolbox-blacklist.conf",
        ]
    );

    assert_eq!(
        views(&changes),
        [
            (
                "module-blacklist",
                "r8169".to_owned(),
                Summary::of(SummaryCode::DriverBlacklist, "r8169")
            ),
            (
                "module-blacklist",
                "wl".to_owned(),
                Summary::of(SummaryCode::DriverAllow, "wl")
            ),
        ]
    );
}

#[test]
fn an_applied_change_leaves_the_queue_with_the_next_snapshot() {
    let mut changes = ChangeSet::default();

    changes.want::<ModuleBlacklist>(module("r8169"), Toggle::On, &own_blacklist(&[]));
    assert_eq!(changes.len(), 1);

    changes.reconcile(&own_blacklist(&["r8169"]));
    assert!(changes.is_empty());
}

#[test]
fn queued_blacklist_changes_survive_a_save_and_restore() {
    let empty = Snapshot::default();
    let mut changes = ChangeSet::default();

    changes.want::<ModuleBlacklist>(module("r8169"), Toggle::On, &empty);
    changes.want::<ModuleBlacklist>(module("wl"), Toggle::Off, &empty);

    let (restored, problems) = restored(&changes, &empty);

    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(restored.views(), changes.views());
}

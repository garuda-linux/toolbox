//! What leaves the queue once its unit file was deleted outside the app.

use toolbox_plan::Toggle;
use toolbox_state::parts::{ListedUnits, ListedUserUnits};
use toolbox_state::probes::FailedProbes;

use super::super::recheck;
use crate::domains::{
    AurPackages, AurWish, Packages, SystemUnitMasks, SystemUnits, UserUnitMasks, UserUnits,
};
use crate::features::Why;
use crate::test_support::{count, package, unit};
use crate::{ChangeSet, Snapshot};

fn listing(system: &[&str], user: &[&str]) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(FailedProbes::default());
    snapshot.insert(ListedUnits(system.iter().map(|name| unit(name)).collect()));
    snapshot.insert(ListedUserUnits(
        user.iter().map(|name| unit(name)).collect(),
    ));
    snapshot
}

fn at_boot(names: &[&str]) -> ChangeSet {
    let mut changes = ChangeSet::default();

    for name in names {
        changes.want::<SystemUnits>(unit(name), Toggle::On, &Snapshot::default());
    }

    changes
}

/// The keys that leave the queue, `None` while the guard waits.
fn dropped(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<String>> {
    recheck(changes, snapshot)
        .ok()
        .map(|dropped| dropped.into_iter().map(|gone| gone.key).collect())
}

#[test]
fn a_unit_without_a_file_leaves_with_its_name() {
    let mut changes = at_boot(&["gone.service", "sshd.service"]);

    let rejected = recheck(&mut changes, &listing(&["sshd.service"], &[])).unwrap();

    let [gone] = rejected.as_slice() else {
        panic!("{rejected:?}");
    };

    assert_eq!(gone.key, "gone.service");
    assert_eq!(gone.why, Why::text("changes-why-unit-gone", "gone.service"));
    assert_eq!(changes.len(), 1);
}

#[test]
fn each_scope_asks_its_own_listing() {
    let mut changes = at_boot(&["sync.service"]);
    changes.want::<UserUnits>(unit("sync.service"), Toggle::On, &Snapshot::default());

    let listed = listing(&["sync.service"], &["other.service"]);

    assert_eq!(
        dropped(&mut changes, &listed),
        Some(vec!["sync.service".to_owned()])
    );
    assert!(changes.wish::<SystemUnits>(&unit("sync.service")).is_some());
}

#[test]
fn an_instance_stays_while_its_template_has_a_file() {
    let names = ["getty@tty2.service", "getty@a.b.service"];
    let mut changes = at_boot(&names);

    assert_eq!(
        dropped(&mut changes, &listing(&["getty@.service"], &[])),
        Some(Vec::new())
    );
    assert_eq!(
        count(recheck(&mut changes, &listing(&["getty.service"], &[]))),
        Some(names.len())
    );
}

/// systemd masks a unit without a file too.
#[test]
fn a_mask_stays_without_a_file() {
    let mut changes = ChangeSet::default();
    let empty = Snapshot::default();
    changes.want::<SystemUnitMasks>(unit("gone.service"), Toggle::On, &empty);
    changes.want::<UserUnitMasks>(unit("gone.service"), Toggle::On, &empty);

    let listed = listing(&["sshd.service"], &["ssh-agent.socket"]);

    assert_eq!(dropped(&mut changes, &listed), Some(Vec::new()));
}

#[test]
fn a_queued_package_keeps_the_unit_it_may_bring() {
    let empty = Snapshot::default();
    let listed = listing(&["sshd.service"], &[]);

    let mut with_package = at_boot(&["docker.service"]);
    with_package.want::<Packages>(package("docker"), Toggle::On, &empty);
    assert_eq!(dropped(&mut with_package, &listed), Some(Vec::new()));

    let mut with_build = at_boot(&["docker.service"]);
    with_build.want::<AurPackages>(package("docker-git"), AurWish::Paru, &empty);
    assert_eq!(dropped(&mut with_build, &listed), Some(Vec::new()));

    let mut with_removal = at_boot(&["docker.service"]);
    with_removal.want::<Packages>(package("figlet"), Toggle::Off, &empty);
    assert_eq!(
        dropped(&mut with_removal, &listed),
        Some(vec!["docker.service".to_owned()])
    );
}

#[test]
fn an_unread_listing_drops_nothing() {
    let mut changes = at_boot(&["gone.service"]);
    let mut failed = Snapshot::default();

    assert_eq!(dropped(&mut changes, &failed), None, "nothing was read yet");

    failed.insert(FailedProbes::default());
    assert_eq!(dropped(&mut changes, &failed), Some(Vec::new()));
    assert_eq!(dropped(&mut changes, &listing(&[], &[])), Some(Vec::new()));
    assert_eq!(changes.len(), 1);
}

use std::collections::BTreeSet;
use std::fs;

use toolbox_core::domains::{
    AurPackages, AurWish, Groups, Membership, Packages, RemovedUsers, SystemUnits,
};
use toolbox_core::features::Why;
use toolbox_core::features::packages::aur::AurNames;
use toolbox_core::features::packages::queue::Refusal;
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, StepEnd};
use toolbox_plan::protocol::Mode;
use toolbox_plan::{
    GroupName, HomeDirectory, HomeFolder, PackageName, ShellPath, Toggle, UnitName, UserName,
};
use toolbox_state::Snapshot;
use toolbox_state::accounts::{Accounts, Group, User};
use toolbox_state::aur::AurRoute;
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::{EnabledUnits, InstalledPackages, ListedUnits, SyncPackages};
use toolbox_state::probes::FailedProbes;
use toolbox_text::OutsideText;

use super::super::Queue;
use super::super::tests::sendable;
use super::{Dropped, home_stays};
use crate::i18n::FALLBACK;
use crate::i18n::changes::{sentence_in, why_in};

fn package(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

fn user(name: &str) -> UserName {
    UserName::new(name).unwrap()
}

#[test]
fn a_removal_whose_user_is_gone_names_the_home_it_should_have_deleted() {
    let mut changes = ChangeSet::default();
    for (name, home) in [("gtu2", HomeFolder::Delete), ("ada", HomeFolder::Keep)] {
        changes.want::<RemovedUsers>(user(name), home.into(), &Snapshot::default());
    }

    let mut queue = Queue::restored_in_memory(changes);
    assert_eq!(queue.meet(&Snapshot::default()), [], "unread");

    let mut system = Snapshot::default();
    system.insert(Accounts::default());

    assert_eq!(queue.meet(&system), [Dropped::Home(user("gtu2"))]);
    assert!(queue.changes().is_empty());
    assert_eq!(queue.meet(&system), [], "told once");
}

/// A window that regains the focus reads the system while the run lasts,
/// and the read that settles the queue comes after its end.
#[test]
fn a_user_the_queue_itself_removes_is_not_told() {
    for ended in [None, Some(StepEnd::Well)] {
        let (queue, told) = told_after_removal(ended);

        assert_eq!(told, [], "{ended:?}");
        assert_eq!(queue.changes().is_empty(), ended.is_some(), "{ended:?}");
    }
}

#[test]
fn a_user_gone_after_a_removal_that_never_ran_is_told() {
    let (_, told) = told_after_removal(Some(StepEnd::NeverRan));

    assert_eq!(told, [Dropped::Home(user("gtu2"))]);
}

/// What a read without the account tells while the removal runs, or after
/// its step ended as `ended`.
fn told_after_removal(ended: Option<StepEnd>) -> (Queue, Vec<Dropped>) {
    let mut changes = ChangeSet::default();
    changes.want::<RemovedUsers>(
        user("gtu2"),
        HomeFolder::Delete.into(),
        &Snapshot::default(),
    );
    let mut queue = Queue::in_memory(changes);
    let plan = sendable(&queue);
    drop(queue.sent(&plan, Mode::Run));
    queue.plan_started();

    if let Some(end) = ended {
        queue.plan_finished(Some(&move |_| end));
    }

    let mut system = Snapshot::default();
    system.insert(Accounts::default());
    let told = queue.meet(&system);
    (queue, told)
}

#[test]
fn a_home_is_looked_for_where_useradd_makes_it() {
    let root = tempfile::tempdir().unwrap();
    assert!(!home_stays(&user("gtu2"), root.path()));

    fs::create_dir_all(root.path().join("home/gtu2")).unwrap();
    assert!(home_stays(&user("gtu2"), root.path()));
}

#[test]
fn a_build_that_cannot_run_leaves_with_its_reason() {
    let mut system = Snapshot::default();
    system.insert(InstalledPackages([package("sl")].into()));
    system.insert(SyncPackages::default());
    system.insert(AurRoute::Accepted);

    let mut changes = ChangeSet::default();
    for build in ["sl-git", "gone-git", "yay-bin"] {
        changes.want::<AurPackages>(package(build), AurWish::Waiting, &system);
    }

    let mut queue = Queue::restored_in_memory(changes);
    assert_eq!(queue.meet(&system), [], "the AUR's names are not read");

    system.insert(AurNames {
        names: [package("sl-git"), package("yay-bin")].into(),
        conflicts: [(package("sl-git"), vec![package("sl")])].into(),
    });

    let mut dropped: Vec<(String, Why)> = queue
        .meet(&system)
        .into_iter()
        .filter_map(|dropped| match dropped {
            Dropped::Rejected(rejected) => Some((rejected.key, rejected.why)),
            Dropped::Home(_) | Dropped::GarudaUpdate => None,
        })
        .collect();

    dropped.sort_by_key(|(key, _)| key.clone());

    assert_eq!(
        dropped,
        [
            (
                "gone-git".to_owned(),
                Why::text("changes-why-aur-gone", "gone-git")
            ),
            ("sl-git".to_owned(), Why::of(Refusal::Conflicts, "sl")),
        ]
    );
    assert_eq!(queue.changes().len(), 1);
}

#[test]
fn a_protected_removal_leaves_with_its_reason() {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("pacman"), Toggle::Off, &Snapshot::default());
    let mut queue = Queue::restored_in_memory(changes);
    let mut system = Snapshot::default();
    system.insert(InstalledPackages([package("pacman")].into()));
    system.insert(PackageGraph::default());

    let dropped = queue.meet(&system);

    let [Dropped::Rejected(rejected)] = dropped.as_slice() else {
        panic!("{dropped:?}");
    };

    assert_eq!(sentence_in(&FALLBACK, &rejected.summary), "Remove pacman");
    assert_eq!(
        why_in(&FALLBACK, &rejected.why),
        "pacman stays installed. Needed to install and update software."
    );
    assert!(queue.changes().is_empty());
}

/// `gpasswd` could only fail, and the change would stay queued.
#[test]
fn a_membership_leaves_once_its_group_is_deleted_outside() {
    let ada = User {
        name: user("ada"),
        uid: 1000,
        gid: 1000,
        gecos: OutsideText::keep_lines("ada"),
        home: Ok(HomeDirectory::new("/home/ada").unwrap()),
        shell: Ok(ShellPath::new("/bin/bash").unwrap()),
    };

    let makers = Group {
        name: GroupName::new("makers").unwrap(),
        gid: 1001,
        members: BTreeSet::new(),
    };

    let membership = Membership {
        user: ada.name.clone(),
        group: makers.name.clone(),
    };

    let mut accounts = Accounts {
        users: vec![ada],
        groups: vec![makers],
    };

    let mut system = Snapshot::default();
    system.insert(accounts.clone());
    let mut changes = ChangeSet::default();
    changes.want::<Groups>(membership, Toggle::On, &system);
    let mut queue = Queue::in_memory(changes);
    assert_eq!(queue.meet(&system), []);

    accounts.groups.clear();
    system.insert(accounts);
    let dropped = queue.meet(&system);

    let [Dropped::Rejected(rejected)] = dropped.as_slice() else {
        panic!("{dropped:?}");
    };

    assert_eq!(
        why_in(&FALLBACK, &rejected.why),
        "One of the groups does not exist, or is about to be removed."
    );
    assert!(queue.changes().is_empty());
    assert_eq!(queue.ready(), Ok(()));
}

/// `systemctl enable` could only fail, and the change would stay queued.
#[test]
fn a_service_change_leaves_once_its_unit_file_is_deleted_outside() {
    let unit = |name: &str| UnitName::new(name).unwrap();
    let mut system = Snapshot::default();
    system.insert(FailedProbes::default());
    system.insert(EnabledUnits::default());
    system.insert(ListedUnits(
        [unit("own.service"), unit("sshd.service")].into(),
    ));

    let mut changes = ChangeSet::default();
    changes.want::<SystemUnits>(unit("own.service"), Toggle::On, &system);
    let mut queue = Queue::in_memory(changes);
    assert_eq!(queue.meet(&system), []);

    system.insert(ListedUnits([unit("sshd.service")].into()));
    let dropped = queue.meet(&system);

    let [Dropped::Rejected(rejected)] = dropped.as_slice() else {
        panic!("{dropped:?}");
    };

    assert_eq!(
        why_in(&FALLBACK, &rejected.why),
        "The unit file of own.service is gone."
    );
    assert!(queue.changes().is_empty());
}

use std::collections::BTreeSet;

use toolbox_plan::procedure::Invocation;
use toolbox_plan::{
    AccountKind, FullName, HomeChange, HomeDirectory, HomeFiles, HomeFolder, NewHome,
    PlannedAction, UserId,
};
use toolbox_state::accounts::Accounts;

use super::super::home::{Placement, check_uid, place, set_home};
use super::super::now::new_user;
use super::super::rows::user_rows;
use super::super::{Refusal, remove_user};
use super::{queued, snapshot};
use crate::domains::HomeFolders;
use crate::test_support::user_name;
use crate::{ChangeSet, Snapshot, plan};

fn home(path: &str) -> HomeDirectory {
    HomeDirectory::new(path).unwrap()
}

fn uid(value: u32) -> UserId {
    UserId::new(value).unwrap()
}

fn change(path: &str, files: HomeFiles) -> HomeChange {
    HomeChange {
        home: home(path),
        files,
    }
}

fn placed_grace(placement: Placement, snapshot: &Snapshot) -> Result<Vec<String>, Refusal> {
    let user = new_user(
        user_name("hopper"),
        FullName::default(),
        None,
        BTreeSet::new(),
        snapshot,
    )
    .unwrap();

    place(user, placement, snapshot).map(|user| {
        toolbox_plan::RootAction::CreateUser { user }
            .procedure()
            .iter()
            .map(ToString::to_string)
            .collect()
    })
}

#[test]
fn a_new_user_takes_the_defaults_unless_the_dialog_says_otherwise() {
    let snapshot = snapshot();

    assert_eq!(
        placed_grace(Placement::default(), &snapshot).unwrap(),
        ["useradd -m -- hopper"]
    );
    assert_eq!(
        placed_grace(
            Placement {
                home: NewHome::At(home("/srv/hopper")),
                uid: Some(uid(1500)),
                kind: AccountKind::Person,
            },
            &snapshot
        )
        .unwrap(),
        [
            "check the folders above /srv/hopper",
            "useradd -m -d /srv/hopper -u 1500 -- hopper"
        ]
    );
    assert_eq!(
        placed_grace(
            Placement {
                home: NewHome::Absent,
                uid: Some(uid(450)),
                kind: AccountKind::Service,
            },
            &snapshot
        )
        .unwrap(),
        ["useradd -r -M -u 450 -- hopper"]
    );
}

#[test]
fn a_user_id_must_be_free_and_fit_the_kind_of_account() {
    let snapshot = snapshot();

    for (asked, kind, answer) in [
        (None, AccountKind::Person, Ok(())),
        (None, AccountKind::Service, Ok(())),
        (Some(uid(1500)), AccountKind::Person, Ok(())),
        (Some(uid(450)), AccountKind::Service, Ok(())),
        (Some(uid(1000)), AccountKind::Person, Err(Refusal::UidInUse)),
        (Some(uid(1001)), AccountKind::Person, Err(Refusal::UidInUse)),
        (Some(uid(33)), AccountKind::Service, Err(Refusal::UidInUse)),
        (
            Some(uid(450)),
            AccountKind::Person,
            Err(Refusal::UidOutOfRange),
        ),
        (
            Some(uid(1500)),
            AccountKind::Service,
            Err(Refusal::UidOutOfRange),
        ),
    ] {
        assert_eq!(check_uid(asked, kind, &snapshot), answer, "{asked:?}");
        assert_eq!(
            placed_grace(
                Placement {
                    home: NewHome::Standard,
                    uid: asked,
                    kind,
                },
                &snapshot
            )
            .err(),
            answer.err(),
            "{asked:?}"
        );
    }

    assert_eq!(
        check_uid(Some(uid(1500)), AccountKind::Person, &Snapshot::default()),
        Err(Refusal::Unavailable)
    );
}

#[test]
fn nobody_gets_the_home_of_another_account() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();

    assert_eq!(
        placed_grace(
            Placement {
                home: NewHome::At(home("/home/grace")),
                ..Placement::default()
            },
            &snapshot
        ),
        Err(Refusal::HomeTaken)
    );
    assert_eq!(
        set_home(
            &user_name("grace"),
            change("/home/ada", HomeFiles::Move),
            &mut changes,
            &snapshot
        ),
        Err(Refusal::HomeTaken)
    );
    assert!(changes.is_empty());
}

#[test]
fn a_new_home_queues_with_its_choice_and_the_old_path_takes_it_back() {
    let snapshot = snapshot();
    let accounts = snapshot.part::<Accounts>().unwrap();
    let mut changes = ChangeSet::default();
    let grace = user_name("grace");

    set_home(
        &grace,
        change("/srv/grace", HomeFiles::Move),
        &mut changes,
        &snapshot,
    )
    .unwrap();

    assert_eq!(queued(&changes), ["home-folders grace"]);
    assert_eq!(
        changes.wish::<HomeFolders>(&grace),
        Some(&change("/srv/grace", HomeFiles::Move))
    );

    let rows = user_rows(accounts, &snapshot, &changes, true);

    assert_eq!(
        rows.first().unwrap().queued.home,
        Some(change("/srv/grace", HomeFiles::Move))
    );
    assert!(!rows.first().unwrap().queued.is_empty());

    let shown: Vec<String> = plan(&changes)
        .steps()
        .iter()
        .flat_map(|step| match &step.action {
            PlannedAction::Root(action) => action.procedure(),
            PlannedAction::User(action) => action.procedure(),
        })
        .filter(|invocation| matches!(invocation, Invocation::Run(_)))
        .map(|invocation| invocation.to_string())
        .collect();

    assert_eq!(shown, ["usermod -d /srv/grace -m -- grace"]);

    set_home(
        &grace,
        change("/srv/grace", HomeFiles::Leave),
        &mut changes,
        &snapshot,
    )
    .unwrap();
    assert_eq!(
        changes.wish::<HomeFolders>(&grace),
        Some(&change("/srv/grace", HomeFiles::Leave))
    );

    set_home(
        &grace,
        change("/home/grace", HomeFiles::Move),
        &mut changes,
        &snapshot,
    )
    .unwrap();
    assert!(changes.is_empty());
}

#[test]
fn the_home_of_root_of_the_own_account_and_of_a_stranger_stays() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();

    for (user, refusal) in [
        ("root", Refusal::Root),
        ("toor", Refusal::Root),
        ("ada", Refusal::CurrentUser),
        ("ghost", Refusal::UnknownUser),
        ("http", Refusal::OutsideUserRange),
        ("nobody", Refusal::OutsideUserRange),
    ] {
        assert_eq!(
            set_home(
                &user_name(user),
                change("/srv/elsewhere", HomeFiles::Move),
                &mut changes,
                &snapshot
            ),
            Err(refusal),
            "{user}"
        );
    }

    assert_eq!(
        set_home(
            &user_name("grace"),
            change("/srv/grace", HomeFiles::Move),
            &mut changes,
            &Snapshot::default()
        ),
        Err(Refusal::Unavailable)
    );
    assert!(changes.is_empty());
}

#[test]
fn a_removed_user_takes_its_queued_home_change_along() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    let grace = user_name("grace");

    set_home(
        &grace,
        change("/srv/grace", HomeFiles::Move),
        &mut changes,
        &snapshot,
    )
    .unwrap();
    remove_user(&grace, HomeFolder::Keep, &mut changes, &snapshot).unwrap();

    assert_eq!(queued(&changes), ["removed-users grace"]);
}

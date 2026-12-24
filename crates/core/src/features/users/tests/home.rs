use serde_json::json;
use toolbox_plan::{
    AccountKind, HomeChange, HomeDirectory, HomeFiles, HomeFolder, NewHome, NewUserParts,
    PlannedAction, UserId, UserName,
};
use toolbox_state::accounts::Accounts;
use toolbox_text::OutsideText;

use super::super::account::{AccountEdit, set_account};
use super::super::home::check_uid;
use super::super::now::new_user;
use super::super::rows::user_rows;
use super::super::{Refusal, recheck, remove_user};
use super::now::hopper;
use super::{queued, snapshot};
use crate::domains::HomeFolders;
use crate::test_support::{count, restore_saved, user, user_name};
use crate::{ChangeSet, Snapshot, plan};

pub(super) fn home(path: &str) -> HomeDirectory {
    HomeDirectory::new(path).unwrap()
}

fn uid(value: u32) -> UserId {
    UserId::new(value).unwrap()
}

pub(super) fn change(path: &str, files: HomeFiles) -> HomeChange {
    HomeChange {
        home: home(path),
        files,
    }
}

/// An edit of the home folder alone.
pub(super) fn set_home(
    user: &UserName,
    home: HomeChange,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let edit = AccountEdit {
        home: Some(home),
        ..AccountEdit::default()
    };

    set_account(user, edit, changes, snapshot)
}

/// `snapshot` with `folder` as the home of the account `name`.
pub(super) fn living_in(
    mut snapshot: Snapshot,
    name: &str,
    folder: &Result<HomeDirectory, OutsideText>,
) -> Snapshot {
    let mut accounts = snapshot.part::<Accounts>().unwrap().clone();
    for user in &mut accounts.users {
        if user.name.as_str() == name {
            user.home = folder.clone();
        }
    }

    snapshot.insert(accounts);
    snapshot
}

fn added(parts: NewUserParts, snapshot: &Snapshot) -> Result<Vec<String>, Refusal> {
    new_user(parts, snapshot).map(|user| {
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
        added(hopper(), &snapshot).unwrap(),
        ["useradd -m -- hopper"]
    );
    assert_eq!(
        added(
            NewUserParts {
                home: NewHome::At(home("/srv/hopper")),
                uid: Some(uid(1500)),
                ..hopper()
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
        added(
            NewUserParts {
                home: NewHome::Absent,
                uid: Some(uid(450)),
                kind: AccountKind::Service,
                ..hopper()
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
            added(
                NewUserParts {
                    uid: asked,
                    kind,
                    ..hopper()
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
        added(
            NewUserParts {
                home: NewHome::At(home("/home/grace")),
                ..hopper()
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

/// [`snapshot`] with `hopper`, a third person.
pub(super) fn with_hopper() -> Snapshot {
    let mut snapshot = snapshot();
    let mut accounts = snapshot.part::<Accounts>().unwrap().clone();
    accounts.users.push(user("hopper", 1003, 1003));
    snapshot.insert(accounts);
    snapshot
}

/// The second usermod would find the folder of the first.
#[test]
fn two_accounts_never_queue_for_one_new_home() {
    let snapshot = with_hopper();
    let mut changes = ChangeSet::default();
    let new = change("/srv/shared", HomeFiles::Move);
    set_home(&user_name("grace"), new.clone(), &mut changes, &snapshot).unwrap();

    assert_eq!(
        set_home(&user_name("hopper"), new.clone(), &mut changes, &snapshot),
        Err(Refusal::HomeTaken)
    );
    assert_eq!(
        set_home(
            &user_name("hopper"),
            change("/srv/shared/hopper", HomeFiles::Move),
            &mut changes,
            &snapshot
        ),
        Err(Refusal::HomeInsideAnother)
    );
    assert_eq!(
        set_home(&user_name("grace"), new, &mut changes, &snapshot),
        Ok(()),
        "its own queued folder is no other account's"
    );
    assert_eq!(queued(&changes), ["home-folders grace"]);
}

#[test]
fn a_restored_queue_keeps_one_of_two_accounts_with_one_new_home() {
    let new = json!({ "home": "/srv/shared", "files": "move" });
    let mut changes = restore_saved(&[
        ("home-folders", json!("grace"), new.clone()),
        ("home-folders", json!("hopper"), new),
    ]);

    assert_eq!(count(recheck(&mut changes, &with_hopper())), Some(1));
    assert_eq!(queued(&changes), ["home-folders hopper"]);
}

/// The helper refuses to make a folder or to move files there. An entry
/// alone runs no such check, and a service's folder belongs to root.
#[test]
fn nothing_is_made_or_moved_inside_the_home_of_another_person() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    let grace = user_name("grace");
    let inside = "/home/ada/sub";

    assert_eq!(
        added(
            NewUserParts {
                home: NewHome::At(home(inside)),
                ..hopper()
            },
            &snapshot
        ),
        Err(Refusal::HomeInsideAnother)
    );
    assert_eq!(
        set_home(
            &grace,
            change(inside, HomeFiles::Move),
            &mut changes,
            &snapshot
        ),
        Err(Refusal::HomeInsideAnother)
    );
    assert!(changes.is_empty());

    for free in [
        change(inside, HomeFiles::Leave),
        change("/home/adam", HomeFiles::Move),
        change("/home/http/sub", HomeFiles::Move),
    ] {
        assert_eq!(set_home(&grace, free, &mut changes, &snapshot), Ok(()));
    }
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

    let shown: Vec<String> = plan(&changes)
        .steps()
        .iter()
        .flat_map(|step| match &step.action {
            PlannedAction::Root(action) => action.procedure(),
            PlannedAction::User(action) => action.procedure(),
        })
        .map(|invocation| invocation.to_string())
        .collect();

    assert_eq!(
        shown.last().unwrap(),
        "usermod -d /srv/grace -m -- grace  # runs to its end, also after a stop"
    );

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
        ("ada", Refusal::CurrentUserHome),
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

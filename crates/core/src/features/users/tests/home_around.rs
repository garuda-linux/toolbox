//! The helper moves files only to a folder that is not there yet, so none
//! that holds the home of another account.

use toolbox_plan::{HomeDirectory, HomeFiles, HomeFolder};
use toolbox_text::OutsideText;

use super::super::{Refusal, recheck, remove_user};
use super::home::{change, home, living_in, set_home, with_hopper};
use crate::test_support::{count, user_name};
use crate::{ChangeSet, Snapshot};

/// The accounts once somebody gave ada a home in `/srv/shared`.
fn ada_in_shared() -> Snapshot {
    ada_at(&Ok(home("/srv/shared/ada")))
}

fn ada_at(folder: &Result<HomeDirectory, OutsideText>) -> Snapshot {
    living_in(with_hopper(), "ada", folder)
}

#[test]
fn no_files_move_to_a_folder_around_the_home_of_another_account() {
    let snapshot = ada_in_shared();
    let mut changes = ChangeSet::default();

    for (files, answer) in [
        (HomeFiles::Move, Err(Refusal::HomeAroundAnother)),
        (HomeFiles::Leave, Ok(())),
    ] {
        let around = change("/srv/shared", files);
        assert_eq!(
            set_home(&user_name("hopper"), around, &mut changes, &snapshot),
            answer
        );
    }
}

#[test]
fn a_queued_move_keeps_the_folders_above_it_free() {
    for (inner, outer, answer) in [
        (
            HomeFiles::Move,
            HomeFiles::Move,
            Err(Refusal::HomeAroundAnother),
        ),
        (HomeFiles::Move, HomeFiles::Leave, Ok(())),
        (HomeFiles::Leave, HomeFiles::Move, Ok(())),
    ] {
        let snapshot = with_hopper();
        let mut changes = ChangeSet::default();
        let inside = change("/srv/shared/grace", inner);
        set_home(&user_name("grace"), inside, &mut changes, &snapshot).unwrap();

        let around = change("/srv/shared", outer);
        assert_eq!(
            set_home(&user_name("hopper"), around, &mut changes, &snapshot),
            answer,
            "{inner:?} {outer:?}"
        );
    }
}

/// A new account is made at once and may take a queued folder.
#[test]
fn a_queued_move_goes_once_another_account_lives_in_its_folder() {
    let mut changes = ChangeSet::default();
    let shared = change("/srv/shared", HomeFiles::Move);
    set_home(&user_name("grace"), shared, &mut changes, &with_hopper()).unwrap();

    assert_eq!(count(recheck(&mut changes, &ada_in_shared())), Some(1));
    assert!(changes.is_empty());
}

/// `/etc/passwd` may list `/srv/shared/ada/`, which is the same folder.
#[test]
fn a_home_listed_with_a_trailing_slash_counts_too() {
    let snapshot = ada_at(&Err(OutsideText::keep_lines("/srv/shared/ada/")));

    for (folder, answer) in [
        ("/srv/shared/ada", Refusal::HomeTaken),
        ("/srv/shared/ada/sub", Refusal::HomeInsideAnother),
        ("/srv/shared", Refusal::HomeAroundAnother),
    ] {
        let moved = change(folder, HomeFiles::Move);
        let mut changes = ChangeSet::default();
        assert_eq!(
            set_home(&user_name("hopper"), moved, &mut changes, &snapshot),
            Err(answer),
            "{folder}"
        );
    }
}

/// userdel would remove the account and then keep the folder.
#[test]
fn a_home_another_account_lives_in_is_not_deleted_with_its_account() {
    let hopper = user_name("hopper");
    let inside = ada_at(&Err(OutsideText::keep_lines("/home/hopper/ada/")));
    let mut changes = ChangeSet::default();

    assert_eq!(
        remove_user(&hopper, HomeFolder::Delete, &mut changes, &inside),
        Err(Refusal::HomeHoldsAnother)
    );
    remove_user(&hopper, HomeFolder::Keep, &mut changes, &inside).unwrap();

    let elsewhere = with_hopper();
    let mut queued_inside = ChangeSet::default();
    let into = change("/home/hopper/grace", HomeFiles::Leave);
    set_home(&user_name("grace"), into, &mut queued_inside, &elsewhere).unwrap();

    assert_eq!(
        remove_user(&hopper, HomeFolder::Delete, &mut queued_inside, &elsewhere),
        Err(Refusal::HomeHoldsAnother)
    );
}

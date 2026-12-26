use toolbox_plan::{FullName, HomeChange, HomeDirectory, HomeFiles, ShellPath};
use toolbox_state::parts::CurrentShells;

use super::super::account::{AccountEdit, Changes, Fields, check_account, set_account};
use super::super::home::home_movable;
use super::super::{Refusal, set_shell};
use super::{queued, snapshot};
use crate::ChangeSet;
use crate::test_support::user_name;

fn everything(home: &str) -> AccountEdit {
    AccountEdit {
        full_name: Some(FullName::new("Grace King").unwrap()),
        shell: Some(ShellPath::new("/usr/bin/fish").unwrap()),
        home: Some(HomeChange {
            home: HomeDirectory::new(home).unwrap(),
            files: HomeFiles::Move,
            from: None,
        }),
    }
}

fn fields(home: &str, move_files: bool) -> Fields {
    Fields {
        full_name: "Grace King".to_owned(),
        shell: "/usr/bin/fish".to_owned(),
        home: home.to_owned(),
        move_files,
    }
}

#[test]
fn the_move_flag_alone_changes_no_home_folder() {
    let start = fields("/home/grace", false);
    let now = fields("/home/grace", true);

    let changes = Changes::between(&start, &now, "/home/grace");

    assert!(!changes.any());
    assert!(changes.home.is_none());
}

#[test]
fn a_moved_folder_takes_the_move_flag_along() {
    let start = fields("/home/grace", false);
    let now = fields("/srv/grace", true);

    let changes = Changes::between(&start, &now, "/home/grace");

    assert_eq!(
        changes.edit().and_then(|edit| edit.home),
        Some(HomeChange {
            home: HomeDirectory::new("/srv/grace").unwrap(),
            files: HomeFiles::Move,
            from: None,
        })
    );
}

#[test]
fn one_edit_queues_name_shell_and_home_together() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();

    set_account(
        &user_name("grace"),
        everything("/srv/grace"),
        &mut changes,
        &snapshot,
    )
    .unwrap();

    let mut shown = queued(&changes);
    shown.sort();
    assert_eq!(
        shown,
        [
            "full-names grace",
            "home-folders grace",
            "login-shells grace"
        ]
    );
}

/// The home folder of the own account cannot move, so the name typed in
/// the same dialog does not queue alone either.
#[test]
fn a_refused_part_queues_nothing_of_the_edit() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();

    for (user, edit, refusal) in [
        ("ada", everything("/srv/ada"), Refusal::CurrentUserHome),
        ("http", everything("/srv/http"), Refusal::OutsideUserRange),
        ("grace", everything("/home/ada"), Refusal::HomeTaken),
        (
            "grace",
            AccountEdit {
                shell: Some(ShellPath::new("/usr/bin/false").unwrap()),
                ..everything("/srv/grace")
            },
            Refusal::ShellNotListed,
        ),
        ("root", everything("/srv/root"), Refusal::Root),
    ] {
        assert_eq!(
            check_account(&user_name(user), &edit, &ChangeSet::default(), &snapshot),
            Err(refusal),
            "{user}"
        );
        assert_eq!(
            set_account(&user_name(user), edit, &mut changes, &snapshot),
            Err(refusal),
            "{user}"
        );
    }

    assert!(changes.is_empty());
}

#[test]
fn the_dialog_learns_before_a_click_whether_the_home_may_move() {
    let snapshot = snapshot();

    assert_eq!(home_movable(&user_name("grace"), &snapshot), Ok(()));
    assert_eq!(
        home_movable(&user_name("ada"), &snapshot),
        Err(Refusal::CurrentUserHome)
    );
    assert_eq!(
        home_movable(&user_name("http"), &snapshot),
        Err(Refusal::OutsideUserRange)
    );

    let name_only = AccountEdit {
        full_name: Some(FullName::new("Ada L.").unwrap()),
        ..AccountEdit::default()
    };

    assert_eq!(
        check_account(
            &user_name("ada"),
            &name_only,
            &ChangeSet::default(),
            &snapshot
        ),
        Ok(())
    );
}

/// A login shell would open a login to a service. Its name may change.
#[test]
fn a_system_account_gets_no_shell_but_a_new_name() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    let http = user_name("http");
    let fish = ShellPath::new("/usr/bin/fish").unwrap();

    let shell_only = AccountEdit {
        shell: Some(fish.clone()),
        ..AccountEdit::default()
    };

    let name_only = AccountEdit {
        full_name: Some(FullName::new("Web server").unwrap()),
        ..AccountEdit::default()
    };

    assert_eq!(
        check_account(&http, &shell_only, &ChangeSet::default(), &snapshot),
        Err(Refusal::OutsideUserRange)
    );
    assert_eq!(
        set_shell(&http, fish, &mut changes, &snapshot),
        Err(Refusal::OutsideUserRange)
    );
    assert_eq!(
        check_account(&http, &name_only, &ChangeSet::default(), &snapshot),
        Ok(())
    );
    assert!(changes.is_empty());
}

/// A value the account has changes nothing, so no guard of a change has
/// anything to refuse.
#[test]
fn a_value_the_account_has_passes_every_guard() {
    let mut snapshot = snapshot();
    let bash = ShellPath::new("/usr/bin/bash").unwrap();
    snapshot.insert(CurrentShells(
        ["ada", "http"]
            .map(|user| (user_name(user), bash.clone()))
            .into(),
    ));

    let mut changes = ChangeSet::default();
    let same = |home: &str| AccountEdit {
        full_name: None,
        shell: Some(bash.clone()),
        home: Some(HomeChange {
            home: HomeDirectory::new(home).unwrap(),
            files: HomeFiles::Move,
            from: None,
        }),
    };

    for user in ["ada", "http"] {
        let edit = same(&format!("/home/{user}"));

        assert_eq!(
            set_account(&user_name(user), edit, &mut changes, &snapshot),
            Ok(()),
            "{user}"
        );
    }

    assert_eq!(queued(&changes), Vec::<String>::new());
}

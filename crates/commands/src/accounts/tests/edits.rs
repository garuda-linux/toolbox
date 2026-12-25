//! `users edit` and the groups of `users add`.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;

use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, EditUser};
use toolbox_core::{ChangeSet, plan};
use toolbox_plan::{PlannedAction, RootAction};
use toolbox_state::parts::CurrentShells;

use super::super::home::is_missing;
use super::super::{add, edit, edit_onto, home_note};
use super::{Answers, add_args, snapshot};

fn edit_args(user: &str) -> EditUser {
    EditUser {
        user: user.parse().unwrap(),
        full_name: None,
        shell: None,
        add_groups: Vec::new(),
        remove_groups: Vec::new(),
        home: None,
        move_files: false,
        confirm: Confirm::default(),
    }
}

#[test]
fn an_unknown_group_is_named_with_the_list_that_has_them() {
    let joins = EditUser {
        add_groups: vec!["audio".parse().unwrap(), "nosuchgrp".parse().unwrap()],
        ..edit_args("hopper")
    };

    let leaves = EditUser {
        remove_groups: vec!["nosuchgrp".parse().unwrap()],
        ..edit_args("hopper")
    };

    let mut new = add_args("grace");
    new.groups = vec!["nosuchgrp".parse().unwrap()];
    let mut prompt = Answers {
        terminal: true,
        secrets: vec!["s3cret!", "s3cret!"],
        stdin: None,
    };

    let refusals = [
        edit(&joins, &snapshot()).unwrap_err(),
        edit(&leaves, &snapshot()).unwrap_err(),
        add(&new, &snapshot(), &mut prompt).unwrap_err(),
    ];

    for refused in refusals {
        assert_eq!(refused.exit(), Exit::Unavailable);
        assert_eq!(
            refused.message(),
            "no group is called `nosuchgrp`, see `groups list`"
        );
    }
}

#[test]
fn a_new_home_folder_that_is_missing_is_said_when_no_file_moves() {
    let entry = EditUser {
        home: Some("/srv/garuda-toolbox-test/none".parse().unwrap()),
        ..edit_args("hopper")
    };

    assert_eq!(
        home_note(&entry).unwrap(),
        "no file is moved, so /srv/garuda-toolbox-test/none must exist already, or hopper has no home folder at the next login"
    );

    let moving = EditUser {
        move_files: true,
        ..entry
    };

    assert_eq!(home_note(&moving), None);
    assert_eq!(home_note(&edit_args("hopper")), None);
}

#[test]
fn a_file_is_no_home_folder_and_a_folder_is_one() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    std::fs::write(&file, "").unwrap();

    assert!(!is_missing(dir.path()));
    assert!(is_missing(&file));
    assert!(is_missing(&file.join("below")));
    assert!(is_missing(&dir.path().join("none")));
}

#[test]
fn a_folder_that_cannot_be_looked_at_counts_as_missing() {
    let dir = tempfile::tempdir().unwrap();
    let closed = dir.path().join("closed");
    std::fs::create_dir_all(&closed).unwrap();
    std::fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();

    let missing = is_missing(&closed.join("sub"));

    // The folder of the test could not be removed otherwise.
    std::fs::set_permissions(&closed, Permissions::from_mode(0o700)).unwrap();
    assert!(missing);
}

#[test]
fn the_own_home_folder_stays_with_its_own_reason() {
    let moves = EditUser {
        home: Some("/srv/ada".parse().unwrap()),
        move_files: true,
        ..edit_args("ada")
    };

    let refused = edit(&moves, &snapshot()).unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert_eq!(
        refused.message(),
        "this is the account you are logged in with, its home folder cannot change while it runs programs"
    );
}

#[test]
fn joining_a_group_it_is_in_says_why_there_is_nothing_to_do() {
    let same = EditUser {
        add_groups: vec!["audio".parse().unwrap()],
        ..edit_args("hopper")
    };

    let refused = edit(&same, &snapshot()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Success);
    assert_eq!(
        refused.message(),
        "Nothing to do: hopper has these settings already."
    );
}

#[test]
fn an_edit_to_what_the_account_has_is_nothing_to_do() {
    let edits = [
        EditUser {
            shell: Some("/usr/bin/bash".parse().unwrap()),
            ..edit_args("hopper")
        },
        EditUser {
            full_name: Some("".parse().unwrap()),
            ..edit_args("hopper")
        },
        EditUser {
            remove_groups: vec!["wheel".parse().unwrap()],
            ..edit_args("hopper")
        },
    ];

    // The probe reads the shells from /etc/passwd like the accounts.
    let mut system = snapshot();
    system.insert(CurrentShells(
        ["hopper", "ada", "root"]
            .into_iter()
            .map(|name| (name.parse().unwrap(), "/usr/bin/bash".parse().unwrap()))
            .collect(),
    ));

    for same in edits {
        let refused = edit(&same, &system).unwrap_err();

        assert_eq!(refused.exit(), Exit::Success, "{same:?}");
    }
}

#[test]
fn a_mixed_edit_plans_only_what_changes() {
    let mut system = snapshot();
    system.insert(CurrentShells(
        [("hopper".parse().unwrap(), "/usr/bin/bash".parse().unwrap())].into(),
    ));
    let mixed = EditUser {
        shell: Some("/usr/bin/bash".parse().unwrap()),
        add_groups: vec!["wheel".parse().unwrap()],
        ..edit_args("hopper")
    };

    let plan = plan(&edit(&mixed, &system).unwrap());

    assert!(matches!(
        plan.steps()
            .iter()
            .map(|step| &step.action)
            .collect::<Vec<_>>()
            .as_slice(),
        [PlannedAction::Root(RootAction::AddToGroup {
            user: _,
            group: _
        })]
    ));
}

#[test]
fn a_group_to_join_and_leave_at_once_is_a_usage_error() {
    let both = EditUser {
        add_groups: vec!["audio".parse().unwrap()],
        remove_groups: vec!["audio".parse().unwrap()],
        ..edit_args("hopper")
    };

    let refused = edit(&both, &snapshot()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Usage);
    assert_eq!(
        refused.message(),
        "`audio` is named by both --add-group and --remove-group"
    );
}

/// `queue add` twice: the second edit counts the groups the first queued.
#[test]
fn a_second_edit_keeps_the_groups_the_queue_changes() {
    let join = EditUser {
        add_groups: vec!["wheel".parse().unwrap()],
        ..edit_args("hopper")
    };

    let leave = EditUser {
        remove_groups: vec!["audio".parse().unwrap()],
        ..edit_args("hopper")
    };

    for (first, second) in [(&join, &leave), (&leave, &join)] {
        let mut changes = ChangeSet::default();
        edit_onto(first, &snapshot(), &mut changes).unwrap();
        edit_onto(second, &snapshot(), &mut changes).unwrap();

        assert_eq!(changes.len(), 2, "{:?}", changes.views());
    }
}

#[test]
fn leaving_the_primary_group_is_refused_and_not_done_already() {
    let leave = EditUser {
        remove_groups: vec!["audio".parse().unwrap(), "hopper".parse().unwrap()],
        ..edit_args("hopper")
    };

    let refused = edit(&leave, &snapshot()).unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert_eq!(
        refused.message(),
        "`hopper` is the primary group of hopper, and an account always has one"
    );
}

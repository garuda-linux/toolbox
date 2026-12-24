//! An account or a group that waits for its removal takes no other change.

use toolbox_plan::{FullName, HomeFolder, ShellPath, Toggle};

use super::super::account::{AccountEdit, set_account};
use super::super::{
    Refusal, membership_allowed, remove_group, remove_user, set_groups, set_locked, set_shell,
};
use super::{groups, queued, snapshot};
use crate::ChangeSet;
use crate::test_support::{group_name, membership, user_name};

#[test]
fn a_user_that_goes_takes_no_other_change() {
    let snapshot = snapshot();
    let grace = user_name("grace");
    let mut changes = ChangeSet::default();
    remove_user(&grace, HomeFolder::Keep, &mut changes, &snapshot).unwrap();

    let name = AccountEdit {
        full_name: Some(FullName::new("Grace King").unwrap()),
        ..AccountEdit::default()
    };

    let fish = ShellPath::new("/usr/bin/fish").unwrap();
    let refused = [
        set_locked(&grace, Toggle::On, None, &mut changes, &snapshot),
        set_groups(&grace, &groups(&["makers"]), &mut changes, &snapshot),
        set_shell(&grace, fish, &mut changes, &snapshot),
        set_account(&grace, name, &mut changes, &snapshot),
        membership_allowed(
            &membership("grace", "audio"),
            Toggle::Off,
            &changes,
            &snapshot,
        ),
    ];

    assert_eq!(refused, [Err(Refusal::UserLeaving); 5]);
    assert_eq!(queued(&changes), ["removed-users grace"]);
}

#[test]
fn nobody_joins_a_group_that_goes() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    remove_group(&group_name("makers"), &mut changes, &snapshot).unwrap();

    assert_eq!(
        set_groups(
            &user_name("grace"),
            &groups(&["audio", "makers"]),
            &mut changes,
            &snapshot
        ),
        Err(Refusal::GroupLeaving)
    );
    assert_eq!(
        membership_allowed(
            &membership("ada", "makers"),
            Toggle::On,
            &changes,
            &snapshot
        ),
        Err(Refusal::GroupLeaving)
    );

    set_groups(
        &user_name("grace"),
        &groups(&["audio"]),
        &mut changes,
        &snapshot,
    )
    .unwrap();
}

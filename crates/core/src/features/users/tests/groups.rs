use super::super::{Refusal, add_group, group_refusal, missing_group, remove_group, set_groups};
use super::{groups, queued, snapshot};
use crate::domains::{Groups, NewGroups, RemovedGroups};
use crate::test_support::{group_name, membership, user_name};
use crate::{ChangeSet, Snapshot};

#[test]
fn groups_are_added_once_and_system_or_primary_groups_stay() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();

    assert_eq!(
        add_group(&group_name("wheel"), &mut changes, &snapshot),
        Err(Refusal::GroupExists)
    );
    add_group(&group_name("crafts"), &mut changes, &snapshot).unwrap();
    assert_eq!(
        add_group(&group_name("crafts"), &mut changes, &snapshot),
        Err(Refusal::GroupExists)
    );

    for (name, refusal) in [
        ("wheel", Refusal::SystemGroup),
        ("audio", Refusal::SystemGroup),
        ("ada", Refusal::PrimaryGroup),
        ("ghosts", Refusal::UnknownGroup),
    ] {
        assert_eq!(
            remove_group(&group_name(name), &mut changes, &snapshot),
            Err(refusal),
            "{name}"
        );
    }

    assert_eq!(queued(&changes), ["new-groups crafts"]);
}

#[test]
fn removing_a_group_drops_its_queued_memberships_and_can_be_taken_back() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    let makers = group_name("makers");

    add_group(&group_name("crafts"), &mut changes, &snapshot).unwrap();
    set_groups(
        &user_name("grace"),
        &groups(&["audio", "crafts"]),
        &mut changes,
        &snapshot,
    )
    .unwrap();
    assert_eq!(
        queued(&changes),
        [
            "new-groups crafts",
            "groups grace crafts",
            "groups grace makers"
        ]
    );

    remove_group(&makers, &mut changes, &snapshot).unwrap();
    assert_eq!(
        queued(&changes),
        [
            "new-groups crafts",
            "groups grace crafts",
            "removed-groups makers"
        ]
    );
    assert_eq!(
        set_groups(
            &user_name("grace"),
            &groups(&["makers"]),
            &mut changes,
            &snapshot
        ),
        Err(Refusal::GroupLeaving),
        "a group that is about to go takes no members"
    );

    add_group(&makers, &mut changes, &snapshot).unwrap();
    assert_eq!(changes.wish::<RemovedGroups>(&makers), None);

    remove_group(&group_name("crafts"), &mut changes, &snapshot).unwrap();
    assert_eq!(changes.wish::<NewGroups>(&group_name("crafts")), None);
    assert_eq!(changes.wish::<Groups>(&membership("grace", "crafts")), None);
    assert!(changes.is_empty(), "{changes:?}");
}

#[test]
fn the_rule_of_a_new_group_is_asked_without_a_change() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    add_group(&group_name("crafts"), &mut changes, &snapshot).unwrap();
    remove_group(&group_name("makers"), &mut changes, &snapshot).unwrap();
    let before = queued(&changes);

    for (name, answer) in [
        ("wheel", Err(Refusal::GroupExists)),
        ("crafts", Err(Refusal::GroupExists)),
        ("makers", Ok(())),
        ("knitting", Ok(())),
    ] {
        assert_eq!(
            group_refusal(&group_name(name), &changes, &snapshot),
            answer,
            "{name}"
        );
    }

    assert_eq!(queued(&changes), before);

    assert_eq!(
        group_refusal(&group_name("crafts"), &changes, &Snapshot::default()),
        Err(Refusal::Unavailable)
    );
}

#[test]
fn the_first_group_that_neither_exists_nor_is_queued_is_named() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    add_group(&group_name("crafts"), &mut changes, &snapshot).unwrap();
    remove_group(&group_name("makers"), &mut changes, &snapshot).unwrap();

    let named = |names: &[&str]| {
        let wanted: Vec<_> = names.iter().map(|name| group_name(name)).collect();
        missing_group(&wanted, &changes, &snapshot).map(ToString::to_string)
    };

    assert_eq!(named(&["audio", "crafts"]), None);
    assert_eq!(
        named(&["audio", "ghosts", "makers"]).as_deref(),
        Some("ghosts")
    );
    assert_eq!(
        named(&["makers"]).as_deref(),
        Some("makers"),
        "a group queued for removal is gone once the queue is applied"
    );
}

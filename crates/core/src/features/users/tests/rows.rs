use core::time::Duration;
use std::collections::BTreeSet;
use std::time::Instant;

use toolbox_plan::Toggle;
use toolbox_state::accounts::Accounts;

use super::super::rows::{QueuedForUser, group_choices, group_rows, user_rows};
use super::super::{add_group, remove_group, set_groups, set_locked};
use super::{groups, snapshot};
use crate::ChangeSet;
use crate::test_support::{group, group_name, lock_flags, user, user_name};

#[test]
fn user_rows_filter_people_and_show_what_is_queued() {
    let mut snapshot = snapshot();

    // Joining wheel makes grace an admin, whose lock needs the flags.
    snapshot.insert(lock_flags(&[("grace", false), ("ada", false)]));
    let accounts = snapshot.part::<Accounts>().unwrap();
    let mut changes = ChangeSet::default();
    let grace = user_name("grace");

    set_groups(
        &grace,
        &groups(&["makers", "wheel"]),
        &mut changes,
        &snapshot,
    )
    .unwrap();
    set_locked(&grace, Toggle::On, None, &mut changes, &snapshot).unwrap();

    let people = user_rows(accounts, &snapshot, &changes, true);
    let names: Vec<&str> = people.iter().map(|row| row.user.name.as_str()).collect();

    assert_eq!(names, ["grace", "ada"]);

    let row = people.first().unwrap();

    assert_eq!(row.groups, groups(&["grace", "audio", "makers"]));
    assert!(!row.current && row.editable);
    assert_eq!(row.queued.lock, Some(Toggle::On));
    assert_eq!(row.queued.joins, groups(&["wheel"]));
    assert_eq!(row.queued.leaves, groups(&["audio"]));
    assert!(people.last().unwrap().current);
    assert_eq!(people.last().unwrap().queued, QueuedForUser::default());

    let everyone = user_rows(accounts, &snapshot, &changes, false);

    assert_eq!(everyone.len(), 6);
    assert!(
        everyone
            .iter()
            .filter(|account| account.user.is_root())
            .all(|account| !account.editable)
    );
}

#[test]
fn group_rows_show_members_queued_groups_and_what_can_go() {
    let snapshot = snapshot();
    let accounts = snapshot.part::<Accounts>().unwrap();
    let mut changes = ChangeSet::default();

    add_group(&group_name("crafts"), &mut changes, &snapshot).unwrap();
    remove_group(&group_name("makers"), &mut changes, &snapshot).unwrap();

    let rows = group_rows(accounts, &changes);
    let find = |name: &str| rows.iter().find(|row| row.name.as_str() == name).unwrap();

    assert_eq!(rows.len(), 8);
    assert_eq!(find("crafts").gid, None);
    assert_eq!(find("crafts").queued, Some(Toggle::On));
    assert_eq!(find("makers").queued, Some(Toggle::Off));
    assert_eq!(find("wheel").queued, None);
    assert!(find("wheel").system && !find("makers").system);
    assert!(find("ada").primary && !find("makers").primary && !find("crafts").primary);
    assert_eq!(
        find("makers").members,
        BTreeSet::from([user_name("grace"), user_name("ada")])
    );
    assert_eq!(find("ada").members, BTreeSet::from([user_name("ada")]));
}

#[test]
fn group_choices_show_the_state_after_the_queue() {
    let snapshot = snapshot();
    let accounts = snapshot.part::<Accounts>().unwrap();
    let mut changes = ChangeSet::default();
    let grace = user_name("grace");

    add_group(&group_name("crafts"), &mut changes, &snapshot).unwrap();
    remove_group(&group_name("makers"), &mut changes, &snapshot).unwrap();
    set_groups(
        &grace,
        &groups(&["crafts", "wheel"]),
        &mut changes,
        &snapshot,
    )
    .unwrap();

    let choices = group_choices(&grace, accounts, &changes);
    let state: Vec<(&str, bool, bool)> = choices
        .iter()
        .map(|choice| (choice.group.as_str(), choice.member, choice.primary))
        .collect();

    assert_eq!(
        state,
        [
            ("crafts", true, false),
            ("grace", true, true),
            ("wheel", true, false),
            ("ada", false, false),
            ("audio", false, false),
            ("http", false, false),
            ("root", false, false),
        ]
    );
}

#[test]
fn a_host_with_very_many_accounts_gets_its_rows_without_a_wait() {
    let ids = 1000..31_000_u32;
    let accounts = Accounts {
        users: ids
            .clone()
            .map(|id| user(&format!("u{id}"), id, id))
            .collect(),
        groups: ids.map(|id| group(&format!("u{id}"), id, &[])).collect(),
    };

    let changes = ChangeSet::default();
    let start = Instant::now();
    let people = user_rows(&accounts, &snapshot(), &changes, false);
    let all = group_rows(&accounts, &changes);
    let choices = group_choices(&user_name("u1000"), &accounts, &changes);

    assert_eq!(
        (people.len(), all.len(), choices.len()),
        (30_000, 30_000, 30_000)
    );
    assert!(start.elapsed() < Duration::from_secs(5));
}

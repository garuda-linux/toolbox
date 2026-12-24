use std::collections::BTreeSet;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_state::accounts::CurrentUser;

use super::dialogs::type_into;
use super::{from_menu, group_name, name, page_on, sent, system, unlocked};
use crate::command::{Command, UserEdit};

const WHEEL: &str = "wheel (group ID 998, members: 1)";

fn membership_dialog() -> super::Shown {
    from_menu("ada", "Groups…")
}

fn disabled(harness: &super::Shown, label: &str) -> bool {
    harness
        .get_by_role_and_label(Role::Button, label)
        .accesskit_node()
        .is_disabled()
}

#[test]
fn queue_changes_waits_until_the_groups_differ_from_the_start() {
    let mut harness = membership_dialog();
    assert!(disabled(&harness, "Queue Changes"));

    harness.get_by_role_and_label(Role::CheckBox, WHEEL).click();
    harness.run();
    assert!(!disabled(&harness, "Queue Changes"));

    harness.get_by_role_and_label(Role::CheckBox, WHEEL).click();
    harness.run();
    assert!(disabled(&harness, "Queue Changes"));
}

#[test]
fn the_group_search_narrows_the_boxes_and_keeps_the_ticks() {
    let mut harness = membership_dialog();
    type_into(&mut harness, Role::TextInput, "Search groups", "whe");

    assert!(
        harness
            .query_by_role_and_label(Role::CheckBox, "video (group ID 1500, members: 1)")
            .is_none()
    );

    harness.get_by_role_and_label(Role::CheckBox, WHEEL).click();
    harness.run();
    harness.get_by_label("Queue Changes").click();
    harness.run();

    let groups = ["ada", "video", "wheel"].map(group_name);
    assert_eq!(
        sent(&harness),
        [Command::from(UserEdit::SetGroups {
            user: name("ada"),
            groups: BTreeSet::from(groups),
        })]
    );
}

#[test]
fn the_dialog_says_why_the_last_administrator_cannot_leave_wheel() {
    let mut harness = from_menu("grace", "Groups…");
    let refused = "grace is the last administrator";
    assert!(harness.query_by_label_contains(refused).is_none());

    harness.get_by_role_and_label(Role::CheckBox, WHEEL).click();
    harness.run();

    assert!(harness.query_by_label_contains(refused).is_some());
    assert!(disabled(&harness, "Queue Changes"));

    harness.get_by_role_and_label(Role::CheckBox, WHEEL).click();
    harness.run();

    assert!(harness.query_by_label_contains(refused).is_none());
}

#[test]
fn the_dialog_says_why_the_last_administrator_cannot_be_removed() {
    let mut snapshot = system();
    snapshot.insert(CurrentUser(name("ada")));

    let mut harness = page_on(snapshot, unlocked());
    harness.get_by_label("More actions for grace").click();
    harness.run();
    harness.get_by_label("Remove…").click();
    harness.run();

    assert!(
        harness
            .query_by_label_contains("grace is the last administrator")
            .is_some()
    );
    assert!(disabled(&harness, "Queue Removal"));
}

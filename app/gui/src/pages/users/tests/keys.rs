//! Space on a focused row presses the row's button.

use egui::accesskit::Role;
use egui::{Key, pos2};
use egui_kittest::kittest::Queryable as _;
use toolbox_core::ChangeSet;
use toolbox_core::domains::RemovedUsers;
use toolbox_core::testing::Queue as _;
use toolbox_gui_kit::testing::{click_at, press_until, tab_into};
use toolbox_plan::HomeFolder;

use super::{Shown, name, page, page_with_queue, sent, system, unlocked};
use crate::command::{Command, UsersCommand};

const ADA: &str = "ada, Ada Lovelace";

fn press_space(harness: &mut Shown, row: &str) {
    assert!(tab_into(harness, Role::ListItem));
    harness.key_press(Key::Home);
    harness.run();
    assert!(press_until(harness, Key::ArrowDown, Role::ListItem, row));
    harness.key_press(Key::Space);
    harness.run();
}

fn click_beside_the_button(harness: &mut Shown, row: &str) {
    let row = harness.get_by_role_and_label(Role::ListItem, row).rect();
    let at = pos2(row.center().x, row.top() + 3.0);
    click_at(harness, at);
}

#[test]
fn space_on_a_user_opens_edit_and_a_click_beside_the_button_does_not() {
    let mut harness = page(unlocked());
    click_beside_the_button(&mut harness, ADA);
    assert!(harness.state().page.dialog.is_none());

    press_space(&mut harness, ADA);

    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Edit ada")
            .is_some()
    );
}

#[test]
fn space_on_a_user_queued_for_removal_takes_the_removal_back() {
    let snapshot = system();
    let mut changes = ChangeSet::default();
    changes.want::<RemovedUsers>(name("ada"), HomeFolder::Keep.into(), &snapshot);
    let mut harness = page_with_queue(snapshot, unlocked(), changes);

    press_space(&mut harness, ADA);

    assert_eq!(
        sent(&harness),
        [Command::from(UsersCommand::Keep(name("ada")))]
    );
}

#[test]
fn space_on_a_group_asks_for_its_removal_and_a_click_beside_the_button_does_not() {
    let mut harness = page(unlocked());
    harness
        .get_by_role_and_label(Role::RadioButton, "Groups")
        .click();
    harness.run();
    click_beside_the_button(&mut harness, "video");
    assert!(harness.state().page.dialog.is_none());

    press_space(&mut harness, "video");

    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Remove the Group video?")
            .is_some()
    );
}

/// The removal of an account's primary group would be refused, so its row
/// has no button to press.
#[test]
fn space_on_a_primary_group_does_nothing() {
    let mut harness = page(unlocked());
    harness
        .get_by_role_and_label(Role::RadioButton, "Groups")
        .click();
    harness.run();

    press_space(&mut harness, "ada");

    assert!(harness.state().page.dialog.is_none());
}

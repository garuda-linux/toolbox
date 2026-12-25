use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::ChangeSet;
use toolbox_core::features::users::add_group;
use toolbox_gui_kit::testing::painted_text_within;

use super::{group_name, page, page_with_queue, system, unlocked};
use crate::testing::rect_of;

fn groups_tab() -> super::Shown {
    let mut harness = page(unlocked());
    harness
        .get_by_role_and_label(Role::RadioButton, "Groups")
        .click();
    harness.run();
    harness
}

#[test]
fn a_group_queued_as_new_is_refused_when_it_is_typed_again() {
    let snapshot = system();
    let mut changes = ChangeSet::default();
    add_group(&group_name("games"), &mut changes, &snapshot).expect("games is queued");
    let mut harness = page_with_queue(snapshot, unlocked(), changes);
    harness
        .get_by_role_and_label(Role::RadioButton, "Groups")
        .click();
    harness.run();

    harness.get_by_label("Add Group…").click();
    harness.run();
    super::dialogs::type_into(&mut harness, Role::TextInput, "Group name", "games");

    assert!(
        harness
            .query_by_label("A group named games exists already.")
            .is_some()
    );
}

#[test]
fn a_long_group_name_is_cut_before_its_state() {
    const LONG: &str = "gtlongname0123456789012345678901";
    let snapshot = system();
    let mut changes = ChangeSet::default();
    add_group(&group_name(LONG), &mut changes, &snapshot).expect("the group is queued");
    let mut harness = page_with_queue(snapshot, unlocked(), changes);
    harness.set_size(egui::vec2(340.0, 700.0));
    harness.run();
    harness
        .get_by_role_and_label(Role::RadioButton, "Groups")
        .click();
    harness.run();

    let row = harness.get_by_role_and_label(Role::ListItem, LONG).rect();
    let state = painted_text_within(&harness, "Queued: add", row).expect("the state is painted");
    assert!(!state.galley.elided);
}

/// `groupdel` refuses a group that is an account's primary one.
#[test]
fn a_primary_group_offers_no_removal() {
    let harness = groups_tab();

    assert!(harness.query_by_label("Remove ada…").is_none());
    assert!(harness.query_by_label("Remove video…").is_some());
}

/// Every Remove button reads the same, so the column stays straight. The
/// group goes only into the name a screen reader hears.
#[test]
fn the_remove_button_shows_one_word_and_names_its_group() {
    let harness = groups_tab();
    let button = harness.get_by_role_and_label(Role::Button, "Remove video…");

    // "Remove video…" in the button's font is wider than this.
    assert!(button.rect().width() < 110.0, "{:?}", button.rect());
}

#[test]
fn before_the_first_read_placeholder_rows_wait_on_both_tabs() {
    for (tab, name) in [
        ("Users", "Reading the accounts…"),
        ("Groups", "Reading the groups…"),
    ] {
        let mut harness = crate::testing::PageFixture {
            probed: false,
            ..crate::testing::PageFixture::default()
        }
        .harness(super::super::UsersPage::default());

        harness.run();
        harness
            .get_by_role_and_label(Role::RadioButton, tab)
            .click();
        harness.run();

        assert!(
            harness
                .query_by_role_and_label(Role::ProgressIndicator, name)
                .is_some(),
            "{tab}"
        );
    }
}

/// The sort of one tab would take less room than the other's, and the
/// toolbar would stand beside the title on that tab alone.
#[test]
fn the_header_keeps_its_height_on_the_other_tab() {
    for width in (560_u16..1000).step_by(8) {
        let mut harness = page(unlocked());
        harness.set_size(egui::vec2(f32::from(width), 600.0));
        harness.run();
        let users = rect_of(&harness, Role::TextInput, "Search users");
        harness
            .get_by_role_and_label(Role::RadioButton, "Groups")
            .click();
        harness.run();

        let groups = rect_of(&harness, Role::TextInput, "Search groups");
        assert_eq!(users, groups, "{width} wide");
    }
}

#[test]
fn the_groups_of_programs_wait_behind_the_filter() {
    let mut harness = groups_tab();
    let listed = |harness: &super::Shown, group: &str| {
        harness
            .query_by_role_and_label(Role::ListItem, group)
            .is_some()
    };

    assert!(listed(&harness, "video"));
    assert!(!listed(&harness, "wheel"));

    harness
        .get_by_role_and_label(Role::Button, "Hide System Groups")
        .click();
    harness.run();
    assert!(listed(&harness, "wheel"));
}

#[test]
fn a_search_that_finds_only_hidden_groups_offers_them() {
    let mut harness = groups_tab();
    super::dialogs::type_into(&mut harness, Role::TextInput, "Search groups", "whee");

    harness.get_by_label("Show the Match").click();
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::ListItem, "wheel")
            .is_some()
    );
}

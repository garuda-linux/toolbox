use core::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::domains::{NewGroups, RemovedUsers};
use toolbox_core::features::users::listing::{GroupOrder, UserOrder};
use toolbox_core::features::users::run::PageRun;
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, Queued};
use toolbox_gui_kit::testing::{
    focused, painted_text_within, press_until, sideways_handles, tab_into,
};
use toolbox_plan::{HomeFolder, Toggle};
use toolbox_services::locks::Locks;
use toolbox_state::accounts::Accounts;

use super::{group_name, name, page, page_on, page_with_queue, sent, system, unlocked, user};
use crate::command::{Command, UsersCommand};
use crate::users::Users;

#[test]
fn a_frame_with_the_same_inputs_builds_no_user_rows() {
    let mut harness = page(unlocked());
    let built = harness.state().page.users.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.users.builds(), built);
    assert!(harness.query_by_label("Ada Lovelace").is_some());

    harness
        .get_by_role_and_label(Role::Button, "Regular Users Only")
        .click();
    harness.run();
    assert_eq!(harness.state().page.users.builds(), built + 1);
    assert!(
        harness
            .query_by_role_and_label(Role::ListItem, "http")
            .is_some()
    );

    harness.state_mut().fixture.revision += 1;
    harness.run();
    assert_eq!(harness.state().page.users.builds(), built + 2);
}

#[test]
fn return_on_a_row_queued_for_removal_opens_no_edit() {
    let mut harness = page(unlocked());
    harness.state_mut().page.shown.user_order = UserOrder::Name;
    let state = harness.state_mut();
    let snapshot = std::sync::Arc::clone(&state.fixture.snapshot);
    state
        .fixture
        .changes
        .want::<RemovedUsers>(name("ada"), HomeFolder::Keep.into(), &snapshot);
    state.fixture.revision += 1;
    harness.run();

    harness
        .get_by_role_and_label(Role::ListItem, "ada, Ada Lovelace")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();

    assert!(harness.state().page.dialog.is_none());
}

#[test]
fn return_on_a_row_opens_edit() {
    let mut harness = page(unlocked());
    harness.state_mut().page.shown.user_order = UserOrder::Name;
    harness.run();
    harness
        .get_by_role_and_label(Role::ListItem, "ada, Ada Lovelace")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();

    assert!(harness.state().page.dialog.is_some());
}

#[test]
fn a_frame_with_the_same_inputs_builds_no_group_rows() {
    let mut harness = page(unlocked());
    harness
        .get_by_role_and_label(Role::RadioButton, "Groups")
        .click();
    harness.run();
    let built = harness.state().page.groups.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.groups.builds(), built);

    harness.state_mut().page.shown.group_order = GroupOrder::Name;
    harness.run();
    assert_eq!(harness.state().page.groups.builds(), built + 1);

    let state = harness.state_mut();
    let snapshot = std::sync::Arc::clone(&state.fixture.snapshot);
    state
        .fixture
        .changes
        .want::<NewGroups>(group_name("audio"), Queued, &snapshot);
    state.fixture.revision += 1;
    harness.run();
    assert_eq!(harness.state().page.groups.builds(), built + 2);
}

#[test]
fn the_keyboard_hint_shows_while_a_row_has_the_focus() {
    let mut harness = page(unlocked());
    harness.state_mut().page.shown.user_order = UserOrder::Name;
    harness.run();
    let hint = "Arrow keys pick an account. Return edits it, the Menu key opens its other actions.";
    assert!(harness.query_by_label(hint).is_none());

    harness
        .get_by_role_and_label(Role::ListItem, "ada, Ada Lovelace")
        .focus();
    harness.run();

    assert!(harness.query_by_label(hint).is_some());
}

/// The lock state belongs to accounts, so the Groups tab does not repeat
/// it, and the banner reads it again itself.
#[test]
fn an_unknown_lock_state_offers_read_again_on_the_users_tab_only() {
    let mut harness = page(Users::showing(Locks::Unknown, PageRun::None));
    let banner = "Which accounts are locked is not known";

    // The header's button and the banner's.
    let buttons = || harness.query_all_by_role_and_label(Role::Button, "Read Again");
    assert_eq!(buttons().count(), 2);
    buttons().last().unwrap().click();
    harness.run();
    let read = sent(&harness);
    assert!(
        read.contains(&Command::from(UsersCommand::Refresh)),
        "{read:?}"
    );
    assert!(harness.query_by_label_contains(banner).is_some());

    harness
        .get_by_role_and_label(Role::RadioButton, "Groups")
        .click();
    harness.run();

    assert!(harness.query_by_label_contains(banner).is_none());
}

#[test]
fn an_arrow_on_the_only_chip_leaves_the_focus_on_it() {
    let mut harness = page(unlocked());
    harness
        .get_by_role_and_label(Role::Button, "Regular Users Only")
        .focus();
    harness.run();

    for key in [Key::ArrowRight, Key::ArrowDown, Key::ArrowLeft] {
        harness.key_press(key);
        harness.run();
        assert_eq!(
            focused(&harness).as_deref(),
            Some("Regular Users Only"),
            "after {key:?}"
        );
    }
}

#[test]
fn the_chip_says_what_it_hides_under_the_pointer() {
    let mut harness = page(unlocked());
    harness
        .get_by_role_and_label(Role::Button, "Regular Users Only")
        .hover();
    harness.run_steps(60);

    let detail = "Hides the accounts of the system and its services.";
    assert!(harness.query_all_by_label(detail).next().is_some());
}

#[test]
fn the_root_note_stays_inside_its_row() {
    let mut snapshot = system();
    let mut accounts = snapshot.part::<Accounts>().unwrap().clone();
    accounts.users.push(user("root", 0, "root"));
    snapshot.insert(accounts);
    let mut harness = page_on(snapshot, unlocked());
    harness
        .get_by_role_and_label(Role::Button, "Regular Users Only")
        .click();
    harness.run();

    // The narrowest puts the note below the text.
    for width in [776.0, 560.0, 440.0, 340.0] {
        harness.set_size(egui::vec2(width, 1200.0));
        harness.run();

        let row = harness
            .get_by_role_and_label(Role::ListItem, "root, root")
            .rect();

        let note = harness
            .get_by_label("Root accounts are not changed here.")
            .rect();

        // Clear of the separators, which the row's own edges are.
        let inner = row.shrink(6.0);
        assert!(inner.contains_rect(note), "{width}: {note:?} in {row:?}");

        let handles = sideways_handles(&harness);
        assert!(handles.is_empty(), "{width}: sideways bar {handles:?}");
    }
}

#[test]
fn the_buttons_below_the_text_of_a_narrow_row_stay_inside_it() {
    let mut harness = page(unlocked());
    harness.set_size(egui::vec2(340.0, 700.0));
    for (tab, row, button) in [
        ("Users", "ada, Ada Lovelace", "Edit ada…"),
        ("Groups", "video", "Remove video…"),
    ] {
        harness
            .get_by_role_and_label(Role::RadioButton, tab)
            .click();
        harness.run();

        let row = harness.get_by_role_and_label(Role::ListItem, row).rect();
        let button = harness.get_by_role_and_label(Role::Button, button).rect();
        let inner = row.shrink(6.0);
        assert!(inner.contains_rect(button), "{tab}: {button:?} in {row:?}");
    }
}

/// The longest name an account can have, a long full name and every state.
#[test]
fn a_long_user_name_keeps_the_states_and_the_button_in_its_row() {
    const LONG: &str = "gtlongname0123456789012345678901";
    const FULL: &str = "Maximiliana Konstantina von und zu Hohenlohe-Langenburg";
    let mut snapshot = system();
    let mut accounts = snapshot.part::<Accounts>().unwrap().clone();
    accounts.users.push(user(LONG, 1003, FULL));
    snapshot.insert(accounts);

    let mut changes = ChangeSet::default();
    changes.want::<RemovedUsers>(name(LONG), HomeFolder::Keep.into(), &snapshot);
    let locks = Locks::Known(BTreeMap::from([(name(LONG), Toggle::On)]));
    let users = Users::showing(locks, PageRun::None);
    let mut harness = page_with_queue(snapshot, users, changes);

    // The page beside the sidebar in a window 1024 and one 640 px wide.
    for width in [776.0, 440.0] {
        harness.set_size(egui::vec2(width, 700.0));
        harness.run();

        let handles = sideways_handles(&harness);
        assert!(handles.is_empty(), "{width}: sideways bar {handles:?}");
        let row = harness
            .get_by_role_and_label(Role::ListItem, &format!("{LONG}, {FULL}"))
            .rect();

        let name = format!("Unqueue Removal, {LONG}");
        let button = harness.get_by_role_and_label(Role::Button, &name).rect();
        assert!(row.contains_rect(button), "{width}: {button:?} in {row:?}");
        for state in ["Locked", "1 change queued"] {
            let word = painted_text_within(&harness, state, row).expect("the state is painted");
            assert!(!word.galley.elided, "{width}: {state} is cut");
        }
    }
}

/// The width the controls of a user row reserve, in the English and the
/// German text.
#[test]
fn the_user_row_reserves_only_the_width_its_edit_button_and_menu_take() {
    for (locale, reserved) in [("en-US", 160.0_f32), ("de-DE", 200.0)] {
        let width = Rc::new(Cell::new(0.0_f32));
        let measured = Rc::clone(&width);
        let mut harness = toolbox_gui_kit::testing::harness(300.0, 100.0)
            .build_ui(move |ui| measured.set(super::super::row::controls_width(ui, false)));

        let language = locale.parse().expect("a language");
        crate::i18n::set_language(&harness.ctx, &language);
        harness.run();

        assert!(
            width.get() <= reserved,
            "{locale}: the controls reserve {} px, more than {reserved}",
            width.get()
        );
    }
}

/// The dialog of `entry` in ada's row menu, opened with the keyboard, and
/// closed with Escape.
#[test]
fn a_dialog_from_a_row_menu_gives_the_focus_back_to_the_menu_button() {
    for entry in ["Groups…", "Remove…"] {
        let mut harness = page(unlocked());
        assert!(tab_into(&mut harness, Role::ListItem));
        assert!(press_until(
            &mut harness,
            Key::ArrowDown,
            Role::ListItem,
            "ada, Ada Lovelace"
        ));
        harness.key_press(Key::Menu);
        harness.run();
        assert!(press_until(
            &mut harness,
            Key::ArrowDown,
            Role::MenuItem,
            entry
        ));
        harness.key_press(Key::Enter);
        harness.run();
        assert!(harness.query_by_role(Role::Dialog).is_some(), "{entry}");

        harness.key_press(Key::Escape);
        harness.run();

        assert!(harness.query_by_role(Role::Dialog).is_none(), "{entry}");
        assert_eq!(
            focused(&harness).as_deref(),
            Some("More actions for ada"),
            "{entry}"
        );
    }
}

#[test]
fn a_row_without_a_full_name_is_called_by_its_login_alone() {
    let mut harness = page(unlocked());
    harness.state_mut().page.shown.regular_only = false;
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::ListItem, "http")
            .is_some()
    );
}

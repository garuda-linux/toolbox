//! The merged text edited by hand, which nothing but the answer to a
//! question throws away.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, pos2, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui_kit::testing::focused;

use super::Shown;
use super::merges::click;
use super::merges_many::{edit_result, show, three};
use super::merges_narrow::{assert_inside, in_german};
use crate::command::{Command, HomeCommand};

const TYPED: &str = "# typed by hand";
const QUESTION: &str = "Discard Your Edits?";
const DIALOG: &str = "Configuration Files to Merge";

pub(super) fn type_text(harness: &mut Shown, text: &str) {
    harness.get_by_label("Merged text").focus();
    harness.run();
    harness.get_by_label("Merged text").type_text(text);
    harness.run();
}

fn edited() -> Shown {
    let mut harness = three();
    edit_result(&mut harness);
    type_text(&mut harness, TYPED);
    assert!(merged_text(&harness).contains(TYPED));
    harness
}

/// The text in the editor, empty while it does not show.
fn merged_text(harness: &Shown) -> String {
    harness
        .query_by_label("Merged text")
        .and_then(|text| text.accesskit_node().value())
        .unwrap_or_default()
}

fn dialog(harness: &Shown, name: &str) -> bool {
    harness
        .query_by_role_and_label(Role::Dialog, name)
        .is_some()
}

#[test]
fn a_typed_text_stays_while_another_copy_is_shown() {
    let mut harness = edited();

    show(&mut harness, "/etc/pacman.conf");
    assert!(
        merged_text(&harness).contains(TYPED),
        "a click on the open file"
    );

    show(&mut harness, "/etc/locale.gen");
    assert_eq!(merged_text(&harness), "");

    show(&mut harness, "/etc/pacman.conf");
    assert!(merged_text(&harness).contains(TYPED));
}

#[test]
fn a_typed_text_stays_after_back() {
    let mut harness = edited();

    click(&mut harness, Role::Button, "Back");
    assert_eq!(merged_text(&harness), "");

    edit_result(&mut harness);
    assert!(merged_text(&harness).contains(TYPED));
}

#[test]
fn an_unchanged_text_starts_from_the_picks_again() {
    let mut harness = three();
    edit_result(&mut harness);
    assert!(!merged_text(&harness).contains("\nColor\n"));

    click(&mut harness, Role::Button, "Back");
    click(&mut harness, Role::Button, "Take All");
    edit_result(&mut harness);

    assert!(merged_text(&harness).contains("\nColor\n"));
}

#[test]
fn closing_the_dialog_asks_before_a_typed_text_goes() {
    let mut harness = edited();

    harness.key_press(Key::Escape);
    harness.run();
    assert!(dialog(&harness, QUESTION));
    assert!(
        harness
            .query_by_label_contains("for /etc/pacman.conf are not queued yet")
            .is_some()
    );

    click(&mut harness, Role::Button, "Keep Editing");
    assert!(!dialog(&harness, QUESTION));
    assert!(merged_text(&harness).contains(TYPED));
    assert_eq!(harness.state().fixture.sent(), []);

    // Cancel under the comparison of another copy closes the same dialog.
    show(&mut harness, "/etc/locale.gen");
    click(&mut harness, Role::Button, "Cancel");
    assert!(dialog(&harness, QUESTION));

    click(&mut harness, Role::Button, "Discard");
    assert!(!dialog(&harness, DIALOG));
    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(HomeCommand::CloseMerges)]
    );
}

#[test]
fn an_unchanged_text_closes_without_a_question() {
    let mut harness = three();
    edit_result(&mut harness);

    harness.key_press(Key::Escape);
    harness.run();

    assert!(!dialog(&harness, QUESTION));
    assert!(!dialog(&harness, DIALOG));
}

#[test]
fn a_queued_text_closes_without_a_question() {
    let mut harness = edited();

    click(&mut harness, Role::Button, "Queue the Edited Text");
    harness.key_press(Key::Escape);
    harness.run();

    assert!(!dialog(&harness, QUESTION));
    assert!(!dialog(&harness, DIALOG));
}

#[test]
fn a_click_beside_the_dialog_leaves_an_edited_text_open() {
    let mut harness = edited();

    toolbox_gui_kit::testing::click_at(&mut harness, pos2(4.0, 4.0));

    assert!(!dialog(&harness, QUESTION));
    assert!(merged_text(&harness).contains(TYPED));
}

fn refused() -> Shown {
    let mut harness = three();
    edit_result(&mut harness);
    type_text(&mut harness, "\0");
    harness
}

#[test]
fn a_refused_text_leaves_the_buttons_inside_the_dialog() {
    let mut harness = refused();
    assert!(harness.query_by_label_contains("NUL character").is_some());
    assert_inside(&harness, "Queue the Edited Text");
    harness.snapshot("home/merges_refused_dark");
}

#[test]
fn a_refused_text_leaves_the_german_buttons_inside_a_narrow_dialog() {
    for width in [1024.0, 640.0, 480.0] {
        let harness = in_german(refused(), width);
        assert_inside(&harness, "Zurück");
        assert_inside(&harness, "Bearbeiteten Text vormerken");
    }
}

/// The caret stands at the end of the text, where the banner takes its room.
#[test]
fn the_caret_stays_in_view_when_the_banner_comes() {
    let mut harness = three();
    edit_result(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::ArrowDown);
    type_text(&mut harness, "\0");

    let text = harness.get_by_label("Merged text").rect().bottom();
    let banner = harness.get_by_label_contains("NUL character").rect().top();

    assert!(text <= banner, "the text ends at {text}, below {banner}");
}

#[test]
fn the_text_has_the_focus_once_the_editor_opens_and_after_the_question() {
    let mut harness = three();
    edit_result(&mut harness);
    assert!(harness.get_by_label("Merged text").is_focused());

    type_text(&mut harness, TYPED);
    harness.key_press(Key::Escape);
    harness.run();
    click(&mut harness, Role::Button, "Keep Editing");
    assert!(harness.get_by_label("Merged text").is_focused());
}

#[test]
fn the_text_keeps_the_focus_and_the_caret_as_the_window_narrows_and_widens() {
    let mut harness = edited();
    let wide = harness.ctx.content_rect().size();

    for (size, typed) in [(vec2(640.0, 480.0), " narrow"), (wide, " wide")] {
        harness.set_size(size);
        harness.run();
        assert!(harness.get_by_label("Merged text").is_focused(), "{size}");
        harness.event(Event::Text(typed.to_owned()));
        harness.run();
    }

    assert!(merged_text(&harness).contains(&format!("{TYPED} narrow wide")));
}

/// Tab writes one, so the way out with the keyboard is Shift+Tab.
#[test]
fn shift_tab_leaves_the_text_for_the_buttons_and_tab_writes_one() {
    let mut harness = edited();

    harness.key_press(Key::Tab);
    harness.run();
    assert!(merged_text(&harness).contains('\t'));

    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert_eq!(focused(&harness).as_deref(), Some("Back"));
    assert!(merged_text(&harness).contains('\t'));
}

#[test]
fn the_dialog_stays_in_place_as_the_banner_comes() {
    let mut harness = three();
    edit_result(&mut harness);
    let back = harness.get_by_label("Back").rect();

    harness.get_by_label("Merged text").type_text("\0");
    harness.step();
    assert_eq!(harness.get_by_label("Back").rect(), back);
}

/// The queue still holds the merge that took everything.
#[test]
fn picks_set_back_to_keep_after_queueing_ask_before_they_go() {
    let mut harness = three();
    click(&mut harness, Role::Button, "Take All");
    click(&mut harness, Role::Button, "Queue the Merge");
    click(&mut harness, Role::Button, "Keep All");

    harness.key_press(Key::Escape);
    harness.run();

    assert!(dialog(&harness, QUESTION));
}

#[test]
fn picks_set_back_to_keep_before_queueing_close_without_a_question() {
    let mut harness = three();
    click(&mut harness, Role::Button, "Take All");
    click(&mut harness, Role::Button, "Keep All");

    harness.key_press(Key::Escape);
    harness.run();

    assert!(!dialog(&harness, QUESTION));
    assert!(!dialog(&harness, DIALOG));
}

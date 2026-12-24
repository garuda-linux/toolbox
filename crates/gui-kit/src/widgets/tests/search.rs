use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::super::{SearchTexts, push_height, request_search_focus, search_field};
use crate::testing::{click_at, harness, lines_in};

const TEXTS: SearchTexts<'static> = SearchTexts {
    name: "Search services",
    hint: "Name or description",
    clear: "Clear the search",
};

fn field(text: &str) -> Harness<'static, String> {
    let mut harness = harness(400.0, 100.0).build_ui_state(
        |ui, text: &mut String| {
            search_field(ui, "test-search", text, TEXTS, 300.0);
        },
        text.to_owned(),
    );

    harness.run();
    harness
}

#[test]
fn an_empty_field_has_no_clear_button() {
    let harness = field("");

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Clear the search")
            .is_none()
    );
}

#[test]
fn clear_empties_the_field_and_puts_the_focus_back() {
    let mut harness = field("ssh");

    harness
        .get_by_role_and_label(Role::Button, "Clear the search")
        .click();
    harness.run();

    assert_eq!(harness.state(), "");
    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Search services")
            .is_focused()
    );
}

#[test]
fn clear_reports_the_field_changed() {
    let mut harness = harness(400.0, 100.0).build_ui_state(
        |ui, (text, changed): &mut (String, bool)| {
            *changed |= search_field(ui, "test-search", text, TEXTS, 300.0).changed();
        },
        ("ssh".to_owned(), false),
    );

    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Clear the search")
        .click();
    harness.run();

    assert!(harness.state().1);
}

#[test]
fn escape_empties_a_field_with_text_first_then_leaves_it() {
    let mut harness = field("ssh");
    let focused = |shown: &Harness<'_, String>| {
        shown
            .get_by_role_and_label(Role::TextInput, "Search services")
            .is_focused()
    };

    harness
        .get_by_role_and_label(Role::TextInput, "Search services")
        .focus();
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();

    assert_eq!(harness.state(), "");
    assert!(focused(&harness), "the first Escape keeps the focus");

    harness.key_press(egui::Key::Escape);
    harness.run();

    assert!(!focused(&harness), "the second Escape leaves the field");
}

#[test]
fn a_focus_request_focuses_the_field() {
    let mut harness = field("");

    request_search_focus(&harness.ctx);
    harness.run();

    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Search services")
            .is_focused()
    );
}

#[test]
fn a_focus_request_selects_the_text_so_typing_replaces_it() {
    let mut harness = field("cowsay");

    request_search_focus(&harness.ctx);
    harness.run();
    harness.event(egui::Event::Text("putty".to_owned()));
    harness.run();

    assert_eq!(harness.state(), "putty");
}

#[test]
fn a_focus_request_no_field_took_lapses() {
    let mut harness = harness(400.0, 100.0).build_ui_state(
        |ui, (shown, text): &mut (bool, String)| {
            if *shown {
                search_field(ui, "test-search", text, TEXTS, 300.0);
            }
        },
        (false, String::new()),
    );

    harness.run();
    request_search_focus(&harness.ctx);
    harness.run_steps(5);
    harness.state_mut().0 = true;
    harness.run();

    assert!(
        !harness
            .get_by_role_and_label(Role::TextInput, "Search services")
            .is_focused()
    );
}

#[test]
fn the_caret_of_a_focused_empty_field_leaves_the_hint_readable() {
    let mut harness = field("");

    request_search_focus(&harness.ctx);
    harness.run();

    let caret_colour = harness.ctx.global_style().visuals.text_cursor.stroke.color;
    let caret = lines_in(&harness, caret_colour)
        .into_iter()
        .find(|[top, bottom]| (top.x - bottom.x).abs() < f32::EPSILON)
        .expect("a focused field shows its caret");

    let hint = crate::testing::painted_text(&harness, TEXTS.hint).expect("the hint shows");
    let hint_left = hint.pos.x + hint.galley.rect.left();
    let caret_width = harness.ctx.global_style().visuals.text_cursor.stroke.width;

    assert!(
        hint_left >= caret[0].x + caret_width,
        "the hint starts at {hint_left}, the caret at {}",
        caret[0].x
    );
}

/// The field and the rect of its pill, so a test can point at the pill's
/// padding outside the text strip.
fn pill() -> (Harness<'static, (String, Rect)>, Rect) {
    let mut harness = harness(400.0, 100.0).build_ui_state(
        |ui, (text, pill): &mut (String, Rect)| {
            let left_top = ui.cursor().min;
            search_field(ui, "test-search", text, TEXTS, 300.0);
            *pill = Rect::from_min_size(left_top, egui::vec2(300.0, push_height(ui)));
        },
        (String::new(), Rect::NOTHING),
    );

    harness.run();
    let rect = harness.state().1;
    (harness, rect)
}

#[test]
fn a_click_on_the_magnifier_side_of_the_pill_focuses_the_field() {
    let (mut harness, pill) = pill();

    click_at(&mut harness, egui::pos2(pill.left() + 2.0, pill.center().y));

    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Search services")
            .is_focused()
    );
}

#[test]
fn a_click_on_the_strip_above_the_text_focuses_the_field() {
    let (mut harness, pill) = pill();

    click_at(&mut harness, egui::pos2(pill.center().x, pill.top() + 1.0));

    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Search services")
            .is_focused()
    );
}

#[test]
fn the_whole_pill_shows_the_text_cursor() {
    let (mut harness, pill) = pill();

    harness.hover_at(egui::pos2(pill.left() + 2.0, pill.center().y));
    harness.run();

    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::Text
    );
}

#[test]
fn the_pill_adds_no_tab_stop() {
    let (mut harness, _) = pill();

    harness.key_press(egui::Key::Tab);
    harness.run();

    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Search services")
            .is_focused()
    );
}

//! Rows of text in a box of their own, of which only those in sight are
//! laid out.

use egui::accesskit::Role;
use egui::{Key, ScrollArea};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::{TextRow, TextRows};
use crate::testing::{focused, harness, tab_into, wheel_at};
use crate::theme::show_scroll;
use crate::widgets::scroll_by_page_keys;

const COUNT: usize = 200;
const HEIGHT: f32 = 150.0;

#[derive(Debug, Default)]
struct Shown {
    subject: &'static str,
    pressed: Option<usize>,
}

/// Every tenth row leads nowhere.
fn boxed() -> Harness<'static, Shown> {
    let names: Vec<String> = (0..COUNT).map(|place| format!("row{place:03}")).collect();
    let mut harness = harness(300.0, 400.0).build_ui_state(
        move |ui, state: &mut Shown| {
            let rows = TextRows {
                salt: "names",
                subject: state.subject,
                name: "Required by",
                max_height: HEIGHT,
            };

            let pressed = rows.show(ui, names.len(), |index| {
                if index % 10 == 9 {
                    TextRow::Plain(&names[index])
                } else {
                    TextRow::Button(&names[index])
                }
            });

            state.pressed = pressed.or(state.pressed);
        },
        Shown::default(),
    );

    harness.run();
    harness
}

fn drawn(harness: &Harness<'_, Shown>) -> usize {
    harness.query_all_by_label_contains("row").count()
}

#[test]
fn only_the_rows_in_sight_are_laid_out() {
    let harness = boxed();

    assert!((4..12).contains(&drawn(&harness)), "{}", drawn(&harness));
    assert!(harness.query_by_role(Role::List).is_some());
}

#[test]
fn a_click_presses_its_row() {
    let mut harness = boxed();
    harness
        .get_by_role_and_label(Role::Button, "row002")
        .click();
    harness.run();

    assert_eq!(harness.state().pressed, Some(2));
}

#[test]
fn the_keys_reach_a_plain_row_and_it_is_text() {
    let mut harness = boxed();
    assert!(tab_into(&mut harness, Role::Button));
    for _ in 0..9_usize {
        harness.key_press(Key::ArrowDown);
        harness.run();
    }

    let plain = harness.get_by_role_and_label(Role::Label, "row009");
    assert!(plain.is_focused());
}

#[test]
fn end_scrolls_to_the_last_row_and_enter_presses_it() {
    let mut harness = boxed();
    let top = harness.get_by_label("row000").rect().top();
    assert!(tab_into(&mut harness, Role::Button));

    harness.key_press(Key::End);
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(focused(&harness).as_deref(), Some("row198"));
    let row = harness.get_by_role_and_label(Role::Button, "row198").rect();
    assert!(row.top() >= top && row.bottom() <= top + HEIGHT, "{row:?}");

    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().pressed, Some(198));
}

/// The wheel can move the Tab stop out of sight, and Tab still finds it.
#[test]
fn a_tab_stop_out_of_sight_comes_back_with_tab() {
    let mut harness = boxed();
    let middle = harness.get_by_label("row002").rect().center();

    wheel_at(&mut harness, middle, -900.0);
    assert!(harness.query_by_label("row040").is_some());

    harness.key_press(Key::Tab);
    harness.run();

    assert_eq!(focused(&harness).as_deref(), Some("row000"));
    assert!(harness.query_by_label("row001").is_some());
}

#[test]
fn another_subject_starts_at_its_top() {
    let mut harness = boxed();
    assert!(tab_into(&mut harness, Role::Button));
    harness.key_press(Key::End);
    harness.run();
    assert!(harness.query_by_label("row001").is_none());

    harness.state_mut().subject = "gegl";
    harness.run();

    assert!(harness.query_by_label("row001").is_some());
}

#[test]
fn a_page_key_scrolls_the_page_around_the_rows() {
    let mut harness = harness(300.0, 400.0).build_ui(|ui| {
        show_scroll(ui, ScrollArea::vertical(), |ui| {
            let rows = TextRows {
                salt: "names",
                subject: "page",
                name: "Required by",
                max_height: HEIGHT,
            };

            rows.show(ui, COUNT, |_| TextRow::Plain("row"));
            for line in 0_u8..60 {
                ui.label(format!("Line {line}"));
            }

            scroll_by_page_keys(ui, ui.clip_rect());
        });
    });

    harness.run();
    let top = harness.get_by_label("Line 0").rect().top();
    harness.key_press(Key::PageDown);
    harness.run();
    assert!(harness.get_by_label("Line 0").rect().top() < top - 150.0);
}

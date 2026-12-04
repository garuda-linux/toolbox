use egui::accesskit::Role;
use egui::epaint::text::CharIndex;
use egui::{Key, TextBuffer as _, TextEdit};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::super::field::text_field_with_unit;
use super::super::{NumberCommit, NumberField};
use super::committed;
use super::digits::Digits;
use crate::testing::{harness, painted_text};

const WIDTH: f32 = 72.0;

fn shown(value: u32) -> egui_kittest::Harness<'static, u32> {
    let mut harness = harness(300.0, 80.0).build_ui_state(
        |ui, value: &mut u32| {
            NumberField::new("Pings", value, 1..=30)
                .width(WIDTH)
                .show(ui);
        },
        value,
    );

    harness.run();
    harness
}

fn type_and_press(harness: &mut egui_kittest::Harness<'static, u32>, text: &str, key: Key) {
    harness
        .get_by_role_and_label(Role::SpinButton, "Pings")
        .click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness.run();
    harness
        .get_by_role_and_label(Role::SpinButton, "Pings")
        .type_text(text);
    harness.run();
    harness.key_press(key);
    harness.run();
}

#[test]
fn a_typed_number_is_held_to_the_range_and_bad_text_keeps_the_value() {
    assert_eq!(committed("12", &(1..=30)), Some(12));
    assert_eq!(committed("99", &(1..=30)), Some(30));
    assert_eq!(committed("0", &(1..=30)), Some(1));
    assert_eq!(committed("", &(1..=30)), None);
    assert_eq!(committed("99999999999999", &(1..=30)), Some(30));
}

#[test]
fn the_digits_end_at_the_right_of_the_field() {
    let harness = shown(5);
    let field = harness
        .get_by_role_and_label(Role::SpinButton, "Pings")
        .rect();

    let digits = painted_text(&harness, "5").expect("the number is painted");
    let right = digits.pos.x + digits.galley.rect.right();
    let padding = f32::from(super::super::field::FRAME_WIDTH);

    assert!((field.width() - WIDTH).abs() < 1.0, "{}", field.width());
    assert!(
        (field.right() - padding - right).abs() < 1.5,
        "the digits end at {right}, the field at {}",
        field.right()
    );
}

#[test]
fn enter_commits_the_number_held_to_its_range() {
    let mut harness = shown(5);
    type_and_press(&mut harness, "99", Key::Enter);

    assert_eq!(*harness.state(), 30);
}

/// A screen reader can focus the field of a window the desktop has not
/// focused, as the headless self-test does.
#[test]
fn a_number_typed_while_the_window_lacks_focus_is_committed() {
    let mut harness = shown(5);
    harness.input_mut().focused = false;
    type_and_press(&mut harness, "12", Key::Enter);

    assert_eq!(*harness.state(), 12);
}

#[test]
fn letters_are_not_typed_and_escape_keeps_the_value() {
    let mut harness = shown(5);
    type_and_press(&mut harness, "1x2", Key::Enter);
    assert_eq!(*harness.state(), 12);

    type_and_press(&mut harness, "7", Key::Escape);
    assert_eq!(*harness.state(), 12);
}

fn painted_at<State>(harness: &egui_kittest::Harness<'_, State>, text: &str) -> egui::Rect {
    let shape = painted_text(harness, text).expect("the text is painted");
    shape.galley.rect.translate(shape.pos.to_vec2())
}

fn assert_centred_group<State>(
    harness: &egui_kittest::Harness<'_, State>,
    (role, name): (Role, &str),
    (digits, unit): (&str, &str),
) {
    let field = harness.get_by_role_and_label(role, name).rect();
    let digits = painted_at(harness, digits);
    let unit = painted_at(harness, unit);
    let gap = unit.left() - digits.right();
    let group = f32::midpoint(digits.left(), unit.right());

    assert!(gap > 0.0 && gap < 12.0, "{digits:?} then {unit:?}");
    assert!(
        (group - field.center().x).abs() < 1.0,
        "{digits:?} {unit:?} in {field:?}"
    );
}

#[test]
fn a_text_field_with_a_unit_centres_the_two_as_well() {
    let mut harness = harness(300.0, 80.0).build_ui(|ui| {
        let mut text = "60".to_owned();
        let edit = TextEdit::singleline(&mut text).desired_width(WIDTH);
        text_field_with_unit(ui, edit, "min").accessible_name("Minutes");
    });

    harness.run();
    assert_centred_group(&harness, (Role::TextInput, "Minutes"), ("60", "min"));
}

#[test]
fn a_letter_typed_between_digits_leaves_the_caret_after_the_digits() {
    let mut digits = Digits::of(12);

    assert_eq!(digits.insert_text("x", CharIndex(1)), 0);
    assert_eq!(digits.insert_text("a3b", CharIndex(1)), 1);
    assert_eq!(digits.as_str(), "132");
}

fn focused(value: u32) -> egui_kittest::Harness<'static, u32> {
    let mut harness = shown(value);
    harness
        .get_by_role_and_label(Role::SpinButton, "Pings")
        .click();
    harness.run();
    harness
}

#[test]
fn up_and_down_step_the_number_at_once_and_keep_to_the_range() {
    let mut harness = focused(5);

    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(*harness.state(), 6);

    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(*harness.state(), 4);

    let mut at_end = focused(30);
    at_end.key_press(Key::ArrowUp);
    at_end.run();
    assert_eq!(*at_end.state(), 30);
    assert!(
        at_end
            .get_by_role_and_label(Role::SpinButton, "Pings")
            .accesskit_node()
            .is_focused(),
        "Up keeps the focus in the field"
    );
}

#[test]
fn a_screen_reader_hears_the_number_and_its_range() {
    let harness = shown(5);
    let node = harness.get_by_role_and_label(Role::SpinButton, "Pings");
    let node = node.accesskit_node();

    assert_eq!(node.numeric_value(), Some(5.0_f64));
    assert_eq!(node.min_numeric_value(), Some(1.0_f64));
    assert_eq!(node.max_numeric_value(), Some(30.0_f64));
}

/// Two fields named alike keep their own typing. Their ids come from the
/// salts, so digits typed into the first never show in the second.
#[test]
fn fields_named_alike_keep_their_own_typing() {
    let mut harness = harness(300.0, 120.0).build_ui_state(
        |ui, values: &mut (u32, u32)| {
            NumberField::new("Pings", &mut values.0, 1..=30)
                .width(WIDTH)
                .id_salt("first")
                .show(ui);
            NumberField::new("Pings", &mut values.1, 1..=30)
                .width(WIDTH)
                .id_salt("second")
                .show(ui);
        },
        (3, 7),
    );

    harness.run();
    harness
        .query_all_by_role_and_label(Role::SpinButton, "Pings")
        .next()
        .expect("the first field")
        .click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness.run();
    harness
        .query_all_by_role_and_label(Role::SpinButton, "Pings")
        .next()
        .expect("the first field")
        .type_text("9");
    harness.run();

    let values: Vec<Option<String>> = harness
        .query_all_by_role_and_label(Role::SpinButton, "Pings")
        .map(|node| node.value())
        .collect();

    assert_eq!(values, [Some("9".to_owned()), Some("7".to_owned())]);
}

fn committing(value: u32) -> egui_kittest::Harness<'static, (u32, Option<NumberCommit>)> {
    let mut harness = harness(300.0, 80.0).build_ui_state(
        |ui, (value, last): &mut (u32, Option<NumberCommit>)| {
            let shown = NumberField::new("Pings", value, 1..=30)
                .width(WIDTH)
                .show(ui);

            *last = shown.commit.or(*last);
        },
        (value, None),
    );

    harness.run();
    harness
}

fn type_into(
    harness: &mut egui_kittest::Harness<'static, (u32, Option<NumberCommit>)>,
    text: &str,
) {
    harness
        .get_by_role_and_label(Role::SpinButton, "Pings")
        .click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    harness.run();
    if text.is_empty() {
        harness.key_press(Key::Backspace);
    } else {
        harness
            .get_by_role_and_label(Role::SpinButton, "Pings")
            .type_text(text);
    }

    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}

#[test]
fn a_number_held_to_the_range_says_what_was_asked_and_kept() {
    let mut harness = committing(5);

    type_into(&mut harness, "99");

    assert_eq!(
        *harness.state(),
        (
            30,
            Some(NumberCommit::Set {
                asked: 99,
                kept: 30
            })
        )
    );
}

#[test]
fn an_emptied_field_commits_cleared_and_keeps_the_value() {
    let mut harness = committing(5);

    type_into(&mut harness, "");

    assert_eq!(*harness.state(), (5, Some(NumberCommit::Cleared)));
}

#[test]
fn leaving_the_field_unchanged_commits_nothing() {
    let mut harness = committing(5);

    type_into(&mut harness, "5");

    assert_eq!(*harness.state(), (5, None));
}

#[test]
fn a_step_is_a_commit_of_its_own() {
    let mut harness = committing(5);
    harness
        .get_by_role_and_label(Role::SpinButton, "Pings")
        .click();
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();

    assert_eq!(
        *harness.state(),
        (6, Some(NumberCommit::Set { asked: 6, kept: 6 }))
    );
}

#[test]
#[expect(
    clippy::reversed_empty_ranges,
    reason = "the range a caller gets wrong"
)]
fn a_reversed_range_holds_the_number_between_its_ends() {
    let mut harness = harness(300.0, 80.0).build_ui_state(
        |ui, value: &mut u32| {
            NumberField::new("Pings", value, 30..=1)
                .width(WIDTH)
                .show(ui);
        },
        5,
    );

    harness.run();
    type_and_press(&mut harness, "99", Key::Enter);

    assert_eq!(*harness.state(), 30);
}

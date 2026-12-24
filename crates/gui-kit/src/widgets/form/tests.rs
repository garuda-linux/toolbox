use egui::accesskit::{Live, Role};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::{form_note, form_row};
use crate::testing::harness;

const PROBLEM: &str = "This name is taken.";

fn with_note(
    hint: &'static str,
    problem: Option<&'static str>,
) -> egui_kittest::Harness<'static, String> {
    let mut harness = harness(600.0, 200.0).build_ui_state(
        move |ui, text: &mut String| {
            let field =
                form_row(ui, "Name", |ui| ui.text_edit_singleline(text)).accessible_name("Name");

            form_note(ui, &field, hint, problem);
        },
        String::new(),
    );

    harness.run();
    harness
}

#[test]
fn a_problem_is_the_fields_description_and_is_read_when_it_comes() {
    let harness = with_note("Lower case letters.", Some(PROBLEM));

    let field = harness.get_by_role(Role::TextInput);
    assert_eq!(
        field.accesskit_node().description().as_deref(),
        Some(PROBLEM)
    );
    let note = harness.get_by_label(PROBLEM);
    assert_eq!(note.accesskit_node().live(), Live::Polite);
}

#[test]
fn a_hint_is_the_fields_description_and_no_status() {
    let harness = with_note("Lower case letters.", None);

    let field = harness.get_by_role(Role::TextInput);
    assert_eq!(
        field.accesskit_node().description().as_deref(),
        Some("Lower case letters.")
    );
    let note = harness.get_by_label("Lower case letters.");
    assert_eq!(note.accesskit_node().live(), Live::Off);
}

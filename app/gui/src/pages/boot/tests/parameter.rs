use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::boot::edit::{BootEditError, Edit};
use toolbox_plan::{InvalidNameError, KernelParameter, NameKind, Reason};

use super::{edit, ready, sent};
use crate::boot::BootRefusal;

#[test]
fn enter_adds_the_parameter_and_keeps_the_field_focused() {
    let mut harness = ready();
    harness.get_by_label("New kernel parameter").scroll_to_me();
    harness.run();
    harness.get_by_label("New kernel parameter").click();
    harness.run();
    harness
        .get_by_label("New kernel parameter")
        .type_text("nowatchdog");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();

    assert_eq!(
        sent(&harness),
        [edit(Edit::AddParameter {
            text: "nowatchdog".to_owned(),
            confirmed: false,
        })]
    );
    assert!(harness.get_by_label("New kernel parameter").is_focused());
}

/// The queue takes the parameter without the blank a paste brought along.
#[test]
fn a_parameter_typed_with_a_blank_leaves_the_field_once_it_was_added() {
    let mut harness = ready();
    harness.get_by_label("New kernel parameter").focus();
    harness.run();
    harness
        .get_by_label("New kernel parameter")
        .type_text("nowatchdog ");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();

    let field = harness.get_by_label("New kernel parameter");
    assert_eq!(field.value().unwrap_or_default(), "");
}

/// Why a parameter was refused shows under its field, which keeps the focus,
/// so the parameter can be corrected at once. A banner above the settings
/// would be out of view.
#[test]
fn a_refused_parameter_is_explained_under_its_field_which_keeps_the_focus() {
    let mut harness = ready();
    harness.get_by_label("New kernel parameter").scroll_to_me();
    harness.run();
    harness.get_by_label("New kernel parameter").click();
    harness.run();
    harness
        .get_by_label("New kernel parameter")
        .type_text("a\"b");
    harness.run();
    let invalid = InvalidNameError::new(NameKind::Package, "a\"b", Reason::InvalidCharacter('"'));
    let refusal = BootRefusal::new(BootEditError::Invalid(invalid).code(), "a\"b".to_owned());
    harness
        .state_mut()
        .fixture
        .services
        .boot
        .set_refusal(Some(refusal));
    harness.key_press(Key::Enter);
    harness.run();

    let why = harness
        .get_by_label_contains("a character that is not allowed here")
        .rect();

    let field = harness.get_by_label("New kernel parameter");
    let gap = why.top() - field.rect().bottom();
    assert!((0.0..20.0).contains(&gap), "{gap} under the field");
    assert!(field.is_focused());
    assert!(harness.query_by_label("Dismiss").is_none(), "a banner too");
}

/// A long parameter would fill the page with itself, and not say how much
/// of it is too much.
#[test]
fn a_parameter_that_is_too_long_names_the_limit_in_its_place() {
    let long = "x".repeat(300);
    let mut harness = ready();
    harness.get_by_label("New kernel parameter").focus();
    harness.run();
    harness
        .get_by_label("New kernel parameter")
        .type_text(&long);
    harness.run();
    let invalid = KernelParameter::new(long.as_str()).unwrap_err();
    let code = BootEditError::Invalid(invalid).code();
    let boot = &mut harness.state_mut().fixture.services.boot;
    boot.set_refusal(Some(BootRefusal::new(code, long)));
    harness.key_press(Key::Enter);
    harness.run();

    assert!(
        harness
            .query_by_label("This is too long. A parameter has at most 255 characters.")
            .is_some()
    );
}

/// A refusal of another setting shows as a banner, which moves the button
/// down.
#[test]
fn a_refused_parameter_leaves_the_focus_on_the_button_that_added_it() {
    let mut harness = ready();
    harness.get_by_role_and_label(Role::Button, "Add").focus();
    harness.run();

    let invalid = InvalidNameError::new(NameKind::Package, "a\"b", Reason::InvalidCharacter('"'));
    let refusal = BootRefusal::new(BootEditError::Invalid(invalid).code(), "a\"b".to_owned());
    for shown in [Some(refusal), None] {
        let boot = &mut harness.state_mut().fixture.services.boot;
        boot.set_refusal(shown);
        harness.run();
        assert!(
            harness
                .get_by_role_and_label(Role::Button, "Add")
                .is_focused()
        );
    }
}

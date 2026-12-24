use egui::accesskit::Role;
use egui::{Key, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::super::{counted_disclosure, disclosure, minor_heading, text_button, text_link};
use crate::testing::{harness, tab_into, text_colour};
use crate::tokens;

fn link_shown() -> Harness<'static, bool> {
    let mut harness = harness(300.0, 120.0).build_ui_state(
        |ui, clicked: &mut bool| {
            if text_link(ui, "gegl", "Open gegl").clicked() {
                *clicked = true;
            }
        },
        false,
    );

    harness.run();
    harness
}

#[test]
fn a_text_link_is_a_link_with_its_own_name_and_reports_the_click() {
    let mut harness = link_shown();

    harness
        .get_by_role_and_label(Role::Link, "Open gegl")
        .click();
    harness.run();

    assert!(*harness.state());
}

#[test]
fn a_text_link_answers_the_keyboard() {
    let mut harness = link_shown();

    harness
        .get_by_role_and_label(Role::Link, "Open gegl")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();

    assert!(*harness.state());
}

fn folding(ui: &mut Ui, open: &mut bool) {
    if disclosure(ui, "Files (3)", *open).clicked() {
        *open = !*open;
    }
}

#[test]
fn a_disclosure_says_whether_it_is_open_and_flips_on_a_click() {
    let mut harness = harness(300.0, 120.0).build_ui_state(folding, false);

    harness.run();
    let folded = harness.get_by_role_and_label(Role::Button, "Files (3)");
    assert_eq!(folded.accesskit_node().data().is_expanded(), Some(false));
    folded.click();
    harness.run();

    assert!(*harness.state());
    let open = harness.get_by_role_and_label(Role::Button, "Files (3)");
    assert_eq!(open.accesskit_node().data().is_expanded(), Some(true));
}

#[test]
fn an_inline_button_is_a_button_with_its_own_name() {
    let mut harness = harness(300.0, 120.0).build_ui_state(
        |ui, clicked: &mut bool| {
            if text_button(ui, "+3 more", "Show 3 more").clicked() {
                *clicked = true;
            }
        },
        false,
    );

    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Show 3 more")
        .click();
    harness.run();

    assert!(*harness.state());
}

/// A flat button: it has no underline, and the pointer gives it the fill
/// of a tool button.
#[test]
fn an_inline_button_fills_under_the_pointer_as_a_flat_button() {
    let mut harness =
        harness(300.0, 120.0).build_ui(|ui| _ = text_button(ui, "+3 more", "Show 3 more"));

    harness.run();
    let hover = tokens::current(&harness.ctx).text.gamma_multiply(0.1);
    assert!(crate::testing::filled_rect(&harness, hover).is_none());

    harness
        .get_by_role_and_label(Role::Button, "Show 3 more")
        .hover();
    harness.run();

    let filled = crate::testing::filled_rect(&harness, hover).expect("a hover fill");
    let button = harness
        .get_by_role_and_label(Role::Button, "Show 3 more")
        .rect();

    assert!(filled.contains_rect(button), "{filled:?} {button:?}");
}

#[test]
fn a_minor_heading_is_a_third_level_heading_with_its_count() {
    let harness = harness(300.0, 120.0).build_ui(|ui| minor_heading(ui, "Depends on", Some("12")));

    let heading = harness.get_by_role_and_label(Role::Heading, "Depends on");
    assert_eq!(heading.accesskit_node().data().level(), Some(3));
    assert!(harness.query_by_label("12").is_some());
}

#[test]
fn a_counted_disclosure_shows_its_count_as_a_minor_heading_does() {
    let harness = harness(300.0, 120.0).build_ui(|ui| {
        counted_disclosure(ui, "Files", "4", false);
    });

    let button = harness.get_by_role_and_label(Role::Button, "Files 4");
    assert_eq!(button.accesskit_node().data().is_expanded(), Some(false));

    let tokens = tokens::current(&harness.ctx);
    assert_eq!(text_colour(&harness, "Files"), Some(tokens.text));
    assert_eq!(text_colour(&harness, "4"), Some(tokens.secondary));
}

/// The fill's round ends cut into the words that touch them.
#[test]
fn the_focus_fill_of_a_disclosure_reaches_past_its_chevron_and_count() {
    let mut harness = harness(300.0, 120.0).build_ui(|ui| {
        counted_disclosure(ui, "DKMS Modules", "1", false);
    });

    assert!(tab_into(&mut harness, Role::Button));
    let focus = tokens::current(&harness.ctx).focus_fill;
    let filled = crate::testing::filled_rect(&harness, focus).expect("a focus fill");
    let button = harness.get_by_role(Role::Button).rect();
    assert!(
        filled.left() <= button.left() - 3.0,
        "{filled:?} {button:?}"
    );
    assert!(
        filled.right() >= button.right() + 3.0,
        "{filled:?} {button:?}"
    );
}

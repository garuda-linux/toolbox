use egui::accesskit::Role;
use egui::{Color32, Theme};
use egui_kittest::kittest::Queryable as _;

use super::super::press::{Pointer, item_fill};
use super::super::{ButtonKind, PillButton, removable_tag};
use crate::palette::Palette;
use crate::testing::{double_click_at, harness};
use crate::tokens::Tokens;

fn tokens() -> Tokens {
    Tokens::derive(&Palette::fallback(Theme::Dark), Theme::Dark)
}

#[test]
fn a_pressed_surface_takes_the_step_past_its_hover() {
    let tokens = tokens();

    for rest in [tokens.card, tokens.field] {
        assert_eq!(Pointer::Rest.fill(&tokens, rest), rest);
        assert_eq!(Pointer::Hovered.fill(&tokens, rest), tokens.button_hover);
        assert_eq!(Pointer::Pressed.fill(&tokens, rest), tokens.button_pressed);
    }
}

#[test]
fn a_list_item_looks_as_darkly_draws_it() {
    let tokens = tokens();

    let fill = |selected, pointer| item_fill(&tokens, selected, pointer);

    assert_eq!(fill(false, Pointer::Rest), Color32::TRANSPARENT);
    assert_eq!(fill(true, Pointer::Rest), tokens.accent_tint);
    for pointer in [Pointer::Hovered, Pointer::Pressed] {
        assert_eq!(fill(false, pointer), tokens.item_hover);
        assert_eq!(fill(true, pointer), tokens.tint_hover);
    }
}

/// How often a double click on the one button of `shown` pressed it.
fn presses(shown: fn(&mut egui::Ui) -> egui::Response) -> u8 {
    let mut harness = harness(300.0, 100.0).build_ui_state(
        move |ui, pressed: &mut u8| {
            if shown(ui).clicked() {
                *pressed += 1;
            }
        },
        0,
    );

    harness.run();
    let button = harness.get_by_role(Role::Button).rect().center();
    double_click_at(&mut harness, button);
    *harness.state()
}

#[test]
fn a_double_click_presses_a_push_button_once() {
    let pressed = presses(|ui| PillButton::new("Install", ButtonKind::Soft).show(ui));

    assert_eq!(pressed, 1);
}

#[test]
fn a_double_click_on_a_cross_removes_one_tag() {
    let removed = presses(|ui| removable_tag(ui, "quiet", "Remove quiet"));

    assert_eq!(removed, 1);
}

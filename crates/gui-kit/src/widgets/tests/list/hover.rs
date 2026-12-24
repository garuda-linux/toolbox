use egui::{Rect, Sense, UiBuilder};

use super::super::super::card::shows_hover;
use crate::testing::harness;

#[derive(Default)]
struct Seen {
    lit: bool,
    handle: Option<Rect>,
    button: Option<Rect>,
}

#[test]
fn a_row_keeps_its_hover_under_its_own_button_but_not_under_a_drag() {
    let mut harness = harness(300.0, 120.0).build_ui_state(
        |ui, seen: &mut Seen| {
            seen.handle = Some(ui.button("handle").interact(Sense::drag()).rect);
            let row = ui.scope_builder(UiBuilder::new().sense(Sense::hover()), |ui| {
                seen.button = Some(ui.button("own").rect);
            });

            seen.lit = shows_hover(&row.response);
        },
        Seen::default(),
    );

    assert!(!harness.state().lit, "no pointer");

    let button = harness.state().button.unwrap().center();
    harness.hover_at(button);
    harness.step();
    harness.drag_at(button);
    harness.step();
    assert!(harness.state().lit, "its own button is pressed");

    harness.drop_at(button);
    harness.step();
    let handle = harness.state().handle.unwrap().center();
    harness.hover_at(handle);
    harness.step();
    harness.drag_at(handle);
    harness.step();
    harness.hover_at(button);
    harness.step();
    assert!(!harness.state().lit, "something else is dragged");
}

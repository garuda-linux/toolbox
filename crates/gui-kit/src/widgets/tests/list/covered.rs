//! What a key brings the focus to stands clear of what covers the top edge
//! of the scroll area.

use egui::accesskit::Role;
use egui::{Key, Modifiers, ScrollArea};
use egui_kittest::Harness;
use egui_kittest::kittest::{By, Queryable as _};

use super::super::super::{RowHeights, RowList, switch};
use super::{Item, items, press};
use crate::testing::{harness, tab_into};
use crate::theme::show_scroll;

const COVERED: f32 = 30.0;

/// Ten rows under a heading in an area that shows about four of them.
/// `covered` points of its top are under something else, and the last row
/// has the focus.
fn at_the_end(covered: f32) -> Harness<'static, Vec<Item>> {
    let rows = items(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]);
    let mut harness = harness(400.0, 200.0).build_ui_state(
        move |ui, rows: &mut Vec<Item>| {
            show_scroll(ui, ScrollArea::vertical(), |ui| {
                ui.add_space(COVERED);
                RowList::new("rows", "Rows", RowHeights::Fixed(44.0))
                    .covered_top(covered)
                    .show(ui, rows, |ui, item, _| {
                        _ = switch(ui, false, &format!("Switch {}", item.0));
                    });
            });
        },
        rows,
    );

    assert!(tab_into(&mut harness, Role::ListItem));
    press(&mut harness, Key::End);
    harness
}

/// How far below the window's top the focused widget starts.
fn focus_top(harness: &Harness<'static, Vec<Item>>) -> f32 {
    harness
        .query_all(By::new())
        .find(egui_kittest::Node::is_focused)
        .expect("a widget has the focus")
        .rect()
        .top()
}

#[test]
fn up_stops_below_what_covers_the_top() {
    let mut harness = at_the_end(COVERED);
    for _ in 0_u8..9 {
        press(&mut harness, Key::ArrowUp);
        let top = focus_top(&harness);
        assert!(top >= COVERED, "{top}");
    }
}

#[test]
fn shift_tab_stops_at_a_rows_control_below_what_covers_the_top() {
    let mut harness = at_the_end(COVERED);
    let mut least = f32::INFINITY;
    for _ in 0_u8..9 {
        harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        harness.run();
        least = least.min(focus_top(&harness));
    }

    assert!(least >= COVERED, "{least}");
}

#[test]
fn up_reaches_the_top_edge_of_an_area_that_nothing_covers() {
    let mut harness = at_the_end(0.0);
    let mut least = f32::INFINITY;
    for _ in 0_u8..6 {
        press(&mut harness, Key::ArrowUp);
        least = least.min(focus_top(&harness));
    }

    assert!(least < COVERED, "{least}");
}

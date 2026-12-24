//! A list with a selection: the row under the pointer fills the same cell
//! as the selected one.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::super::super::{RowHeights, RowList};
use super::{Item, items};
use crate::testing::{filled_rect, harness};
use crate::tokens;

#[test]
fn the_row_under_the_pointer_fills_its_whole_cell_as_the_selected_one() {
    let rows: Vec<Item> = items(&["alpha", "beta"]);
    let mut harness = harness(400.0, 200.0).build_ui(move |ui| {
        RowList::new("picks", "Packages", RowHeights::Fixed(44.0))
            .selected(Some("beta"))
            .show(ui, &rows, |ui, item, _row| drop(ui.label(&item.0)));
    });

    harness.run();
    harness
        .get_by_role_and_label(Role::ListItem, "alpha")
        .hover();
    harness.run();

    let tokens = tokens::current(&harness.ctx);
    let hovered = filled_rect(&harness, tokens.item_hover).expect("the hover fill");
    let selected = filled_rect(&harness, tokens.selection).expect("the selection fill");
    let row = harness
        .get_by_role_and_label(Role::ListItem, "alpha")
        .rect();

    assert_eq!(hovered.x_range(), selected.x_range());
    assert_eq!(hovered.height(), selected.height());
    assert_eq!(hovered, row);
}

#[test]
fn screen_readers_hear_which_row_is_selected() {
    let rows: Vec<Item> = items(&["alpha", "beta"]);
    let mut harness = harness(400.0, 200.0).build_ui(move |ui| {
        RowList::new("picks", "Packages", RowHeights::Fixed(44.0))
            .selected(Some("beta"))
            .show(ui, &rows, |ui, item, _row| drop(ui.label(&item.0)));
    });

    harness.run();

    let selected = |name: &str| {
        harness
            .get_by_role_and_label(Role::ListItem, name)
            .accesskit_node()
            .is_selected()
    };

    assert_eq!(selected("beta"), Some(true));
    assert_eq!(selected("alpha"), Some(false));
}

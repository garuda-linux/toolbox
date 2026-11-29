//! The menu a right click opens on a row, as the ⋯ button's menu: a frame
//! whose entries took another width than the menu was laid out for paints
//! nothing of it.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;

use super::super::super::{RowHeights, RowList, menu_item, row_menu};
use super::{Item, items, right_click};
use crate::testing::{harness, painted_text};

const LONG: &str = "Copy the Name of This Unit";

#[test]
fn a_right_click_menu_that_still_changes_its_width_is_not_painted() {
    let rows: Vec<Item> = items(&["alpha"]);
    let mut harness = harness(600.0, 300.0).build_ui_state(
        move |ui, long: &mut bool| {
            RowList::new("units", "Units", RowHeights::Fixed(44.0)).show(
                ui,
                &rows,
                |ui, _item, row| {
                    row_menu(ui, row, "More actions", |ui| {
                        drop(menu_item(ui, if *long { LONG } else { "Copy" }));
                    });
                },
            );
        },
        false,
    );

    harness.run();
    let at = harness
        .get_by_role_and_label(Role::ListItem, "alpha")
        .rect()
        .left_center()
        + egui::vec2(8.0, 0.0);

    right_click(&harness, at);
    harness.run();
    assert!(painted_text(&harness, "Copy").is_some());

    *harness.state_mut() = true;
    harness.step();
    assert!(painted_text(&harness, LONG).is_none());

    harness.run();
    assert!(painted_text(&harness, LONG).is_some());
}

//! A tooltip leaves when something comes between the pointer and what it
//! is about, also while the pointer rests.

use egui::{Area, Id, Order, Pos2, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use crate::testing::harness;
use crate::widgets::Modal;

/// A label with a tooltip under the resting pointer, then `cover` over it.
fn assert_leaves_under(cover: fn(&Ui)) {
    let mut harness = harness(300.0, 300.0).build_ui_state(
        move |ui, covered: &mut bool| {
            ui.add_space(140.0);
            ui.vertical_centered(|ui| ui.label("Row").on_hover_text("Tip"));
            if *covered {
                cover(ui);
            }
        },
        false,
    );

    harness.run();
    harness.get_by_label("Row").hover();
    harness.run_steps(8);
    assert!(shows_tip(&harness), "no tooltip to begin with");

    *harness.state_mut() = true;
    harness.run_steps(4);
    assert!(!shows_tip(&harness), "the tooltip stays over the cover");

    *harness.state_mut() = false;
    harness.run_steps(8);
    assert!(shows_tip(&harness), "the row is under the pointer again");
}

fn shows_tip(harness: &Harness<'static, bool>) -> bool {
    harness.query_by_label("Tip").is_some()
}

#[test]
fn under_a_sheet() {
    assert_leaves_under(|ui| {
        let sheet = Area::new(Id::unique("sheet")).order(Order::Middle);
        sheet.fixed_pos(Pos2::ZERO).show(ui.ctx(), |ui| {
            ui.allocate_space(vec2(300.0, 300.0));
        });
    });
}

#[test]
fn under_a_dialog_beside_the_pointer() {
    assert_leaves_under(|ui| {
        Modal::new(Id::unique("dialog"), "Quit?")
            .top_anchored()
            .show(ui.ctx(), |ui| ui.label("Sure?"));
    });
}

//! A palette section without a page of its own shows its best rows, and
//! its last row shows the rest in place.

use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui::{App, Setup};
use toolbox_gui_kit::testing::tinted_rects;

use crate::common::{launch, palette};

const PALETTE: &str = "Command Palette";

fn buttons(harness: &Harness<'static, App>) -> Vec<String> {
    harness
        .query_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

pub fn row_starting(harness: &Harness<'static, App>, start: &str) -> Rect {
    harness
        .query_all_by_role(Role::Button)
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with(start))
        })
        .expect("a row that starts with the text")
        .rect()
}

#[test]
fn show_all_expands_the_section_and_keeps_the_palette_open() {
    let mut harness = launch(Setup::default());
    palette(&mut harness, "e");

    let before = buttons(&harness);
    let show_all = before
        .iter()
        .find(|label| label.starts_with("Show All") && !label.contains(" in "))
        .expect("a section without a page")
        .clone();

    harness
        .query_all_by_role_and_label(Role::Button, &show_all)
        .next()
        .expect("a section with more rows")
        .click_accesskit();
    harness.run();

    let after = buttons(&harness);

    assert!(
        harness
            .query_by_role_and_label(Role::TextInput, PALETTE)
            .is_some(),
        "the palette stays open"
    );
    let offers = |labels: &[String]| labels.iter().filter(|label| **label == show_all).count();
    assert_eq!(offers(&after) + 1, offers(&before));
    assert!(after.len() > before.len());
}

#[test]
fn the_icon_of_the_marked_row_takes_the_colour_of_its_text() {
    let mut harness = launch(Setup::default());
    palette(&mut harness, "");

    let ink = harness.ctx.global_style().visuals.selection.stroke.color;
    let home = row_starting(&harness, "Home Ctrl+");

    assert!(
        tinted_rects(&harness, ink)
            .iter()
            .any(|icon| home.contains_rect(*icon)),
        "the icon keeps the colour of a row that is not marked"
    );
}

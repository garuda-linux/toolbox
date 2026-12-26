//! A palette section without a page of its own shows its best rows, and
//! its last row shows the rest in place.

use egui::accesskit::Role;
use egui::{Event, Key, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui::{App, Setup};
use toolbox_gui_kit::testing::{focused, tinted_rects};

use crate::common::{launch, palette};

const PALETTE: &str = "Command Palette";

fn options(harness: &Harness<'static, App>) -> Vec<String> {
    harness
        .query_all_by_role(Role::ListBoxOption)
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

pub fn row_starting(harness: &Harness<'static, App>, start: &str) -> Rect {
    harness
        .query_all_by_role(Role::ListBoxOption)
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

    let before = options(&harness);
    let show_all = before
        .iter()
        .find(|label| label.starts_with("Show All") && !label.contains(" in "))
        .expect("a section without a page")
        .clone();

    harness
        .query_all_by_role_and_label(Role::ListBoxOption, &show_all)
        .next()
        .expect("a section with more rows")
        .click_accesskit();
    harness.run();

    let after = options(&harness);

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

/// Orca reads the node with the focus, which follows the marked row.
#[test]
fn a_screen_reader_follows_the_marked_row_and_the_field_keeps_the_keys() {
    let mut harness = launch(Setup::default());
    palette(&mut harness, "");
    assert_eq!(focused(&harness).as_deref(), Some(PALETTE));

    harness
        .get_by_role_and_label(Role::TextInput, PALETTE)
        .type_text("e");
    harness.run();
    let rows = options(&harness);
    assert_eq!(focused(&harness).as_ref(), rows.first());

    for row in &rows[1..3] {
        harness.key_press(Key::ArrowDown);
        harness.run();
        assert_eq!(focused(&harness).as_ref(), Some(row));
    }

    harness.event(Event::Text("r".to_owned()));
    harness.run();
    let field = harness.get_by_role_and_label(Role::TextInput, PALETTE);
    assert_eq!(field.accesskit_node().value().as_deref(), Some("er"));
}

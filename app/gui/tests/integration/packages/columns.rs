//! The list and the details side by side.

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_gui::App;
use toolbox_gui_kit::testing::{lines_in, sideways_handles};
use toolbox_gui_kit::tokens;

use super::{INSTALLED, app, listed, open_package, show_installed};
use crate::common::{SMALLEST, TALL, WIDTH};
use crate::system::settle;

#[test]
fn at_the_narrowest_two_columns_the_list_and_details_do_not_overlap() {
    for (language, chip) in [(None, "Installed 5"), (Some("de-DE"), "Installiert 5")] {
        let mut fixture = app(Theme::Dark, language);
        let harness = fixture.harness();
        show_installed(harness, chip);
        open_package(harness, "gimp", "https://www.gimp.org/");

        let width = narrowest_two_columns(harness);
        let handles = sideways_handles(harness);
        assert!(
            handles.is_empty(),
            "{language:?}: at {width} the details scroll sideways: {handles:?}"
        );

        let line = column_line(harness);
        let rows: Vec<_> = harness
            .query_all_by_role(Role::ListItem)
            .map(|row| row.rect())
            .collect();

        assert!(
            rows.len() >= INSTALLED.len(),
            "{language:?}: at {width} the list shows {rows:?}"
        );

        for rect in rows {
            assert!(
                rect.right() <= line,
                "{language:?}: at {width} the row {rect:?} crosses the line at {line} into the details"
            );
        }
    }
}

/// The narrowest window that still lists the packages beside the open
/// details, found by halving the widths between the smallest and the usual
/// window.
fn narrowest_two_columns(harness: &mut Harness<'static, App>) -> f32 {
    let (mut narrow, mut wide) = (SMALLEST.0, WIDTH);
    for _ in 0..10_u32 {
        let middle = f32::midpoint(narrow, wide);
        harness.set_size(egui::vec2(middle, TALL));
        settle(harness);
        if listed(harness, "leftover") {
            wide = middle;
        } else {
            narrow = middle;
        }
    }

    harness.set_size(egui::vec2(wide, TALL));
    settle(harness);
    wide
}

/// The x of the line the columns draw between the list and the details,
/// the vertical line in the separator colour nearest left of the details'
/// heading. The details column starts a gap right of it.
fn column_line(harness: &Harness<'static, App>) -> f32 {
    let heading = harness.get_by_role_and_label(Role::Heading, "gimp").rect();
    let separator = tokens::current(&harness.ctx).separator;
    lines_in(harness, separator)
        .iter()
        .filter(|[from, to]| (from.x - to.x).abs() < 0.01 && from.x < heading.left())
        .map(|[from, _]| from.x)
        .max_by(f32::total_cmp)
        .expect("the line between the columns")
}

//! A selected item the keys focused shows a line in its text colour along
//! its fill's bottom, as its fill hides the Highlight line of the others.

use egui::accesskit::Role;
use egui::{Key, Theme};
use egui_kittest::kittest::Queryable as _;
use egui_kittest::{Harness, SnapshotResults};

use super::super::{ListItem, NavLook, NavWidth, RowHeights, RowList, nav_row};
use crate::testing::{harness, lines_in, tab_into};
use crate::theme::RADIUS;
use crate::{icons, theme, tokens};

const LOOK: NavLook = NavLook {
    width: NavWidth::Expanded,
    height: 36.0,
};

struct Item(&'static str);

impl ListItem for Item {
    fn key(&self) -> &str {
        self.0
    }

    fn name(&self) -> &str {
        self.0
    }
}

fn shown(theme: Theme, glass: bool) -> Harness<'static> {
    let rows = [Item("alpha"), Item("beta")];
    let builder = harness(300.0, 220.0)
        .with_theme(theme)
        .with_pixels_per_point(2.0);

    let mut harness = builder.build_ui(move |ui| {
        _ = nav_row(ui, icons::GO_HOME, "Home", true, LOOK);
        _ = nav_row(ui, icons::GO_HOME, "Kernels", false, LOOK);
        ui.add_space(12.0);
        RowList::new("picks", "Packages", RowHeights::Fixed(36.0))
            .selected(Some("alpha"))
            .show(ui, &rows, |ui, item, _row| drop(ui.label(item.0)));
    });

    theme::set_translucent(&harness.ctx, glass);
    harness.run();
    harness
}

/// The lines in the selected text colour, as their y and x ends.
fn marks(harness: &Harness<'_>) -> Vec<(f32, f32, f32)> {
    lines_in(harness, tokens::current(&harness.ctx).selection_text)
        .into_iter()
        .map(|[start, end]| (start.y, start.x.min(end.x), start.x.max(end.x)))
        .collect()
}

#[test]
fn the_focused_open_page_shows_a_line_inside_its_highlight() {
    for glass in [false, true] {
        let mut harness = shown(Theme::Dark, glass);
        assert_eq!(marks(&harness), [], "no mark before a key");

        harness.key_press(Key::Tab);
        harness.run();
        assert!(harness.get_by_label("Home").is_focused());

        let row = harness.get_by_label("Home").rect();
        let highlight = super::super::nav::highlight_rect(row);
        let [(y, left, right)] = marks(&harness)[..] else {
            panic!("one mark, glass {glass}: {:?}", marks(&harness));
        };

        assert!((y - (highlight.bottom() - 0.5)).abs() < 0.01, "{y}");
        assert!((left - (highlight.left() + f32::from(RADIUS))).abs() < 0.01);
        assert!((right - (highlight.right() - f32::from(RADIUS))).abs() < 0.01);
    }
}

#[test]
fn the_focused_selected_row_shows_a_line_along_its_bottom() {
    let mut harness = shown(Theme::Dark, false);

    assert!(tab_into(&mut harness, Role::ListItem));
    assert!(
        harness
            .get_by_role_and_label(Role::ListItem, "alpha")
            .is_focused()
    );

    let row = harness
        .get_by_role_and_label(Role::ListItem, "alpha")
        .rect();

    assert_eq!(
        marks(&harness),
        [(row.bottom() - 0.5, row.left(), row.right())]
    );
}

#[test]
fn focused_selected_items_in_both_themes() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [
        (Theme::Dark, "widgets/selected_focus_dark"),
        (Theme::Light, "widgets/selected_focus_light"),
    ] {
        let mut harness = shown(theme, false);
        harness.key_press(Key::Tab);
        harness.run();
        results.add(harness.try_snapshot(format!("{name}_sidebar")));

        assert!(tab_into(&mut harness, Role::ListItem));
        results.add(harness.try_snapshot(format!("{name}_row")));
    }
}

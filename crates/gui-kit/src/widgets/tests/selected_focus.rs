//! A selected item the keys focused shows a ring in its text colour inside
//! its fill, as its fill hides the Highlight line of the others.

use egui::accesskit::Role;
use egui::{Key, Rect, Theme};
use egui_kittest::kittest::Queryable as _;
use egui_kittest::{Harness, SnapshotResults};

use super::super::{ListItem, NavLook, NavWidth, RowHeights, RowList, nav_row};
use crate::testing::{harness, rings_in, tab_into};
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

fn rings(harness: &Harness<'_>) -> Vec<Rect> {
    rings_in(harness, tokens::current(&harness.ctx).selection_text)
}

#[test]
fn the_focused_open_page_shows_a_ring_inside_its_highlight() {
    for glass in [false, true] {
        let mut harness = shown(Theme::Dark, glass);
        assert_eq!(rings(&harness), [], "no mark before a key");

        harness.key_press(Key::Tab);
        harness.run();
        assert!(harness.get_by_label("Home").is_focused());

        let row = harness.get_by_label("Home").rect();
        assert_eq!(
            rings(&harness),
            [super::super::nav::highlight_rect(row).shrink(2.0)],
            "glass {glass}"
        );
    }
}

#[test]
fn the_focused_selected_row_shows_a_ring_inside_its_fill() {
    let mut harness = shown(Theme::Dark, false);

    assert!(tab_into(&mut harness, Role::ListItem));
    let row = harness.get_by_role_and_label(Role::ListItem, "alpha");
    assert!(row.is_focused());
    assert_eq!(rings(&harness), [row.rect().shrink(2.0)]);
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

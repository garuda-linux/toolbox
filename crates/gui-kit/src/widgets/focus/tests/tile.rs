//! A tile the keys focused shows the Highlight line along its bottom, as
//! a focused list row does, and not only the hover fill. A tile under the
//! pointer shows the line in the softer accent.

use egui::{Color32, Key, Theme};
use egui_kittest::kittest::Queryable as _;
use egui_kittest::{Harness, SnapshotResults};

use crate::testing::{harness, lines_in};
use crate::theme::CARD_RADIUS;
use crate::widgets::link_tile;
use crate::{icons, theme, tokens};

fn shown(theme: Theme, glass: bool) -> Harness<'static> {
    let mut harness = harness(400.0, 220.0).with_theme(theme).build_ui(|ui| {
        _ = link_tile(ui, icons::TOOLS, "Maintenance", "Keep it tidy", 300.0);
        _ = link_tile(ui, icons::TOOLS, "Services", "Start and stop", 300.0);
    });

    theme::set_translucent(&harness.ctx, glass);
    harness.run();
    harness
}

/// The lines in `colour`, as their y and x ends.
fn lines(harness: &Harness<'_>, colour: Color32) -> Vec<(f32, f32, f32)> {
    lines_in(harness, colour)
        .into_iter()
        .map(|[start, end]| (start.y, start.x.min(end.x), start.x.max(end.x)))
        .collect()
}

fn marks(harness: &Harness<'_>) -> Vec<(f32, f32, f32)> {
    lines(harness, tokens::current(&harness.ctx).accent_tint)
}

fn hover_marks(harness: &Harness<'_>) -> Vec<(f32, f32, f32)> {
    lines(harness, tokens::current(&harness.ctx).accent_soft)
}

fn bottom_line(harness: &Harness<'_>, label: &str) -> (f32, f32, f32) {
    let tile = harness.get_by_label(label).rect();
    let inset = f32::from(CARD_RADIUS);
    (
        tile.bottom() - 0.5,
        tile.left() + inset,
        tile.right() - inset,
    )
}

#[test]
fn the_focused_tile_shows_a_line_inside_its_corners() {
    for glass in [false, true] {
        let mut harness = shown(Theme::Dark, glass);
        assert_eq!(marks(&harness), [], "no mark before a key");

        harness.key_press(Key::Tab);
        harness.run();
        assert!(harness.get_by_label("Maintenance").is_focused());

        assert_eq!(
            marks(&harness),
            [bottom_line(&harness, "Maintenance")],
            "glass {glass}"
        );
    }
}

#[test]
fn a_tile_under_the_pointer_shows_the_softer_line() {
    for glass in [false, true] {
        let mut harness = shown(Theme::Dark, glass);
        harness.get_by_label("Maintenance").hover();
        harness.run();

        assert_eq!(marks(&harness), [], "glass {glass}");
        assert_eq!(
            hover_marks(&harness),
            [bottom_line(&harness, "Maintenance")],
            "glass {glass}"
        );
    }
}

#[test]
fn focus_wins_over_the_pointer_on_one_tile() {
    let mut harness = shown(Theme::Dark, false);
    harness.key_press(Key::Tab);
    harness.run();
    harness.get_by_label("Maintenance").hover();
    harness.run();

    assert!(harness.get_by_label("Maintenance").is_focused());
    assert_eq!(marks(&harness), [bottom_line(&harness, "Maintenance")]);
    assert_eq!(hover_marks(&harness), []);
}

#[test]
fn a_focused_and_a_hovered_tile_in_both_themes() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [
        (Theme::Dark, "widgets/tile_hover_dark"),
        (Theme::Light, "widgets/tile_hover_light"),
    ] {
        let mut harness = shown(theme, false);
        harness.key_press(Key::Tab);
        harness.run();
        harness.get_by_label("Services").hover();
        harness.run();

        assert_eq!(marks(&harness), [bottom_line(&harness, "Maintenance")]);
        assert_eq!(hover_marks(&harness), [bottom_line(&harness, "Services")]);
        results.add(harness.try_snapshot(name));
    }
}

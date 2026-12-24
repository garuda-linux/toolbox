use egui::{Color32, Key};
use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::testing::lines_in;
use toolbox_gui_kit::theme::CARD_RADIUS;
use toolbox_gui_kit::tokens;

use super::{Shown, greeted};

fn disk_focused(harness: &Shown) -> bool {
    harness.get_by_label_contains("Disk: ").is_focused()
}

/// The lines in `colour`, as their y and x ends.
fn lines(harness: &Shown, colour: Color32) -> Vec<(f32, f32, f32)> {
    lines_in(harness, colour)
        .into_iter()
        .map(|[start, end]| (start.y, start.x.min(end.x), start.x.max(end.x)))
        .collect()
}

fn disk_bottom(harness: &Shown) -> (f32, f32, f32) {
    let tile = harness.get_by_label_contains("Disk: ").rect();
    let inset = f32::from(CARD_RADIUS);
    (
        tile.bottom() - 0.5,
        tile.left() + inset,
        tile.right() - inset,
    )
}

#[test]
fn the_focused_stat_tile_shows_the_highlight_line_inside_its_corners() {
    let mut harness = greeted();
    for _ in 0_u8..40 {
        if disk_focused(&harness) {
            break;
        }

        harness.key_press(Key::Tab);
        harness.run();
    }

    assert!(disk_focused(&harness), "Tab reaches the disk tile");
    let line = tokens::current(&harness.ctx).accent_tint;
    assert_eq!(lines(&harness, line), [disk_bottom(&harness)]);
}

#[test]
fn a_stat_tile_under_the_pointer_shows_the_softer_line() {
    let mut harness = greeted();
    harness.get_by_label_contains("Disk: ").hover();
    harness.run();

    let tokens = tokens::current(&harness.ctx);
    assert_eq!(lines(&harness, tokens.accent_soft), [disk_bottom(&harness)]);
    assert_eq!(lines(&harness, tokens.accent_tint), []);
}

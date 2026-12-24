//! A read of the system in progress, noted above the app's entries. It takes
//! only room the entries leave. An entry that moved when a read starts would
//! take a click aimed at its neighbour.

use egui::{Align, Direction, Layout, Rect, Ui, UiBuilder, pos2, vec2};
use toolbox_gui_kit::widgets::{HIGHLIGHT_TOP, NAV_INSET, loading_indicator, loading_label};

use super::density::Density;
use crate::i18n;

/// The dots and their words in a row above the `foot`, or the dots alone,
/// still named for screen readers, on the collapsed rail. With less than a
/// row `free` there, the dots stand in the gap above the foot's first entry.
pub(super) fn show(ui: &mut Ui, density: Density, foot: Rect, free: f32) {
    let row = density.row;
    let fits = free >= row;
    let middle = if fits {
        foot.top() - row / 2.0
    } else {
        foot.top() + f32::midpoint(density.group_gap, HIGHLIGHT_TOP)
    };

    let start = pos2(foot.left(), middle - row / 2.0);
    let (line, layout) = if density.expanded {
        (
            Rect::from_min_size(start, vec2(foot.width(), row)).with_min_x(start.x + NAV_INSET),
            Layout::left_to_right(Align::Center),
        )
    } else {
        (
            Rect::from_min_size(start, vec2(row, row)),
            Layout::centered_and_justified(Direction::LeftToRight),
        )
    };

    // A child of its own takes no room from the list.
    let mut note = ui.new_child(UiBuilder::new().max_rect(line).layout(layout));
    let text = i18n::text(note.ctx(), "status-reading");
    if fits && density.expanded {
        loading_label(&mut note, &text);
    } else {
        loading_indicator(&mut note, &text);
    }
}

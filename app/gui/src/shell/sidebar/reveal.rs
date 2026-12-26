//! Scrolls the sidebar's list to the open page's entry, or to the one the
//! keyboard is on.

use egui::{Rect, Ui};
use toolbox_gui_kit::widgets::EdgeFade;

use super::edges::reveal;

/// How many frames the entry may take to scroll into place.
const REVEAL_FRAMES: u8 = 12;

/// Lets the entry in sight scroll into place from this frame on.
pub(super) fn start_reveal(ui: &Ui) {
    ui.data_mut(|data| data.insert_temp(revealing_id(), REVEAL_FRAMES));
}

/// The offset the list scrolls to for the `open` entry, once the stops are
/// known. `tops` hold each stop from the list's top, `room` is the room
/// above the first one at rest.
pub(super) fn scroll_to_stop(
    ui: &mut Ui,
    fade: &EdgeFade,
    tops: Vec<f32>,
    room: Option<f32>,
    open: Option<Rect>,
) -> Option<f32> {
    let stops: Vec<f32> = tops
        .into_iter()
        .map(|top| top - room.unwrap_or(0.0))
        .collect();

    if fade.is_cut() {
        room_past_the_end(ui, &stops);
    }

    scroll_to_open(ui, &stops, open?)
}

/// A cut list scrolls on by up to one stop past its last entry, so the
/// last entries too can show with a whole one at the top.
fn room_past_the_end(ui: &mut Ui, stops: &[f32]) {
    let step = stops
        .iter()
        .zip(stops.iter().skip(1))
        .map(|(one, next)| next - one);

    ui.allocate_space(egui::vec2(0.0, step.fold(0.0, f32::max)));
}

fn scroll_to_open(ui: &Ui, stops: &[f32], entry: Rect) -> Option<f32> {
    let id = revealing_id();

    // The sidebar's layout settles over the first frames, so the entry
    // keeps scrolling into place until it holds. Then the user may scroll
    // away.
    let left = ui.data(|data| data.get_temp::<u8>(id)).unwrap_or(0);

    // An entry in sight from the start, as a clicked one is, moves nothing.
    let view = ui.clip_rect().y_range();
    let in_sight = view.contains(entry.top()) && view.contains(entry.bottom());
    let due = left > 0 && !(left == REVEAL_FRAMES && in_sight);
    let by = due.then(|| reveal(ui, stops, entry)).flatten();
    ui.data_mut(|data| match by {
        Some(_) => _ = data.insert_temp(id, left - 1),
        None => _ = data.remove_temp::<u8>(id),
    });
    by
}

/// How many frames the entry may still scroll into place.
fn revealing_id() -> egui::Id {
    egui::Id::unique("toolbox_gui::sidebar::revealing")
}

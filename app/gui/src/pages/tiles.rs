//! Tiles side by side that fill the width of the page.

use egui::Ui;
use toolbox_gui_kit::UiExt as _;

/// Tiles no narrower than `least`. `body` gets the width of one tile.
pub fn tiles_at_least(ui: &mut Ui, most: Option<u8>, least: f32, body: impl FnOnce(&mut Ui, f32)) {
    let gap = ui.tokens().sizes.card_gap;
    let room = ui.available_width();
    let fit = ((room + gap) / (least + gap)).floor();
    let columns = fit.clamp(1.0, most.map_or(f32::INFINITY, f32::from));
    let width = tile_width(ui, columns);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
        body(ui, width);
    });
}

/// The width of one of `columns` tiles that share the room.
pub fn tile_width(ui: &Ui, columns: f32) -> f32 {
    let gap = ui.tokens().sizes.card_gap;
    let room = ui.available_width();

    // Down to whole pixels: a hair over the room makes a wrapping line
    // push the last tile of each line onto its own.
    let pixels = ui.ctx().pixels_per_point();
    (gap.mul_add(1.0 - columns, room) / columns * pixels).floor() / pixels
}

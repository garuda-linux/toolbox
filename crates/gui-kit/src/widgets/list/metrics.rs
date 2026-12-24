//! Row heights from the fonts in use, after spotifast's
//! `card_row_height`: a larger desktop font makes the rows taller instead
//! of cutting their text.

use egui::{Ui, Vec2};

use super::super::card::RIM;
use super::super::layout::{Wrap, capitals_in_line, last_descent, slack_below, text_width};
use crate::fonts::{self, BODY, SMALL, Weight};
use crate::theme::PILL_HEIGHT;
use crate::tokens;

/// The height of one line of text in `weight` at `scale` times the body.
pub(in crate::widgets) fn text_line_height(ui: &Ui, weight: Weight, scale: f32) -> f32 {
    let font = fonts::font(ui.style(), weight, scale);

    // Whole points keep a line and the controls centred on it on one pixel grid.
    ui.ctx().fonts_mut(|fonts| fonts.row_height(&font)).round()
}

/// A title line, with room for the tags and controls beside it, and
/// `lines` lines of small text below, as the rows of a card stack them.
pub fn text_block_height(ui: &Ui, lines: u8) -> f32 {
    text_block_height_with(ui, lines, 0.0)
}

/// [`text_block_height`] for a row whose tallest control is `controls`
/// high, such as a push button, which its title line grows to.
pub fn text_block_height_with(ui: &Ui, lines: u8, controls: f32) -> f32 {
    // A card row's text is at least as tall as a control, with or without
    // one beside it (`split_row`).
    let text = text_line_height(ui, Weight::SemiBold, BODY);
    let line = text.max(PILL_HEIGHT).max(controls);

    if lines == 0 {
        return line;
    }

    // The title line is raised to the last line's descent above its
    // capitals, and the lines below start under its text, as
    // `title_line` leaves them.
    let gap = tokens::current(ui.ctx()).sizes.tight_gap;
    let font = fonts::font(ui.style(), Weight::SemiBold, BODY);
    let rise = capitals_in_line(ui, font, Wrap::OneLine, line) - last_descent(ui);
    let title = line - rise - slack_below(line, text);
    let small = text_line_height(ui, Weight::Regular, SMALL);
    small.mul_add(f32::from(lines), title + gap).max(line)
}

/// A row of the card that fills `ui`, whose
/// [`split_row`](super::super::split_row) holds `text` points of text beside
/// `controls`. It is taller where the row is too narrow for both and the
/// controls go below.
pub fn split_row_height(ui: &Ui, text: f32, controls: Vec2) -> f32 {
    let sizes = tokens::current(ui.ctx()).sizes;
    let full = (RIM + sizes.row_padding.x).mul_add(-2.0, ui.available_width());
    let content = match text_width(full, controls.x, sizes.text_to_control) {
        Some(_) => text,
        None => text + sizes.tight_gap + sizes.caption_gap + controls.y,
    };

    row_height(ui, content)
}

/// A row around `content` points of content: the row padding above and
/// below.
pub fn row_height(ui: &Ui, content: f32) -> f32 {
    let padding = tokens::current(ui.ctx()).sizes.row_padding;
    padding.y.mul_add(2.0, content)
}

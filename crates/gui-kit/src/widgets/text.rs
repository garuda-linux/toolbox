use core::ops::Range;
use std::sync::Arc;

use egui::epaint::text::CharIndex;
use egui::text::TextWrapping;
use egui::{Color32, Galley, RichText, TextBuffer, TextStyle, TextWrapMode, Ui, WidgetText};

use crate::fonts::{self, SMALL, Weight};

#[must_use = "the text does nothing until added to a ui"]
pub fn rich(ui: &Ui, text: &str, weight: Weight, scale: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(fonts::font(ui.style(), weight, scale))
        .color(color)
}

/// Monospace text at the small step, for paths and config lines.
#[must_use = "the text does nothing until added to a ui"]
pub fn mono_small(ui: &Ui, text: &str, color: Color32) -> RichText {
    RichText::new(text)
        .font(fonts::mono(ui.style(), SMALL))
        .color(color)
}

#[must_use = "the galley does nothing until painted"]
pub fn line(ui: &Ui, text: &str, weight: Weight, scale: f32, color: Color32) -> Arc<Galley> {
    WidgetText::from(rich(ui, text, weight, scale, color)).into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Body,
    )
}

pub(super) fn cut(ui: &Ui, text: RichText, width: f32) -> Arc<Galley> {
    WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), width, TextStyle::Body)
}

/// Wraps `text` at `width` and cuts it with "…" after `rows` lines.
pub(super) fn cut_lines(ui: &Ui, text: RichText, width: f32, rows: usize) -> Arc<Galley> {
    let wrapping = TextWrapping {
        max_rows: rows,
        ..TextWrapping::wrap_at_width(width)
    };

    WidgetText::from(text).into_galley_impl(
        ui.ctx(),
        ui.style(),
        wrapping,
        TextStyle::Body.into(),
        ui.text_valign(),
    )
}

/// What a screen reader hears for `label` with an optional `count` after
/// it, built only when one asks.
pub(super) fn spoken_with_count(label: &str, count: Option<&str>) -> String {
    count.map_or_else(|| label.to_owned(), |count| format!("{label} {count}"))
}

/// The bytes of `buffer` that `chars` covers, for a buffer that deletes
/// from its own `String`.
pub(super) fn byte_range(buffer: &impl TextBuffer, chars: Range<CharIndex>) -> Range<usize> {
    let start = buffer.byte_index_from_char_index(chars.start);
    let end = buffer.byte_index_from_char_index(chars.end);
    start.0..end.0
}

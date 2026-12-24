//! A small mark and a word after it on one line, such as a status dot
//! and "Running", one node for screen readers.

use std::sync::Arc;

use egui::{Color32, Galley, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};

use super::text::{cut, line, rich};
use crate::fonts::{SMALL, Weight};
use crate::tokens;

/// `mark` sized, `gap` before `text`, on the middle of its first line, named
/// `label` with `role`. The text takes `ink`, or the secondary colour
/// without one. `paint` draws the mark into its rect.
pub(super) fn mark_and_word(
    ui: &mut Ui,
    (mark, gap): (Vec2, f32),
    (text, ink): (Arc<Galley>, Option<Color32>),
    (role, label): (Role, &str),
    paint: impl FnOnce(&Ui, Rect),
) -> Response {
    let size = vec2(mark.x + gap + text.size().x, text.size().y.max(mark.y));
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(role, true, label));

    if ui.is_rect_visible(rect) {
        let top = rect.center().y - text.size().y / 2.0;
        let line = text.rows.first().map_or(0.0, |row| row.rect().height());
        let mark_top = top + (line - mark.y) / 2.0;
        let mark_rect = Rect::from_min_size(pos2(rect.left(), mark_top), mark);
        paint(ui, mark_rect);

        let at = pos2(mark_rect.right() + gap, top);
        let ink = ink.unwrap_or_else(|| tokens::current(ui.ctx()).secondary);
        ui.painter().galley_with_override_text_color(at, text, ink);
    }

    response
}

/// [`mark_and_word`] for the state `label`, cut at the end of the line with
/// the whole word on hover.
pub(super) fn mark_and_state(
    ui: &mut Ui,
    (mark, gap): (Vec2, f32),
    (label, ink): (&str, Option<Color32>),
    paint: impl FnOnce(&Ui, Rect),
) -> Response {
    let secondary = tokens::current(ui.ctx()).secondary;
    let room = (ui.available_width() - mark.x - gap).max(0.0);
    let whole = line(ui, label, Weight::Medium, SMALL, secondary);
    let fits = whole.size().x <= room;
    let text = if fits {
        whole
    } else {
        cut(ui, rich(ui, label, Weight::Medium, SMALL, secondary), room)
    };

    let response = mark_and_word(ui, (mark, gap), (text, ink), (Role::Label, label), paint);
    if fits {
        response
    } else {
        response.on_hover_text(label)
    }
}

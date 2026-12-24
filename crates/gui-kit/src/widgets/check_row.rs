//! A row across a card with a check box and its label, the whole row one
//! target. For a choice that waits for a later button, where a switch
//! would read as taking effect at once.

use egui::{Rect, Response, Role, Sense, Shadow, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};

use super::card::in_card_row;
use super::check::{box_fill, mark, mark_shadow};
use super::list::text_line_height;
use super::painted_row::{PaintedRow, painted_row};
use super::press::Pointer;
use super::rich;
use super::text::cut;
use super::top_light::paint_top_light;
use crate::fonts::{BODY, SMALL, Weight};
use crate::theme::CHECK_RADIUS;
use crate::tokens;

pub const CHECK_ROW_HEIGHT: f32 = 40.0;
const HEIGHT_WITH_LINE: f32 = 56.0;
/// How far the target, its hover fill and its focus line reach left of the box,
/// into the margin, so the box lines up with the fields and text of its
/// column.
const PADDING_X: f32 = 12.0;
/// Darkly's `CheckBox_Size`, the slot the box and its mark fill.
const BOX: f32 = 18.0;
/// The box sits 1 px into the slot on each side, as Darkly's frame does.
const SQUARE: f32 = BOX - 2.0;
/// Breeze's `CheckBox_ItemSpacing`, between the slot and the label.
const GAP: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct CheckRowTexts<'a> {
    pub label: &'a str,
    /// Under the label in secondary text, cut with "…" when too long.
    pub line: &'a str,
    /// The line's whole text, for the tooltip and the accessible
    /// description.
    pub full: &'a str,
}

#[derive(Clone, Copy)]
struct Words<'a> {
    label: &'a str,
    line: Option<&'a str>,
    tooltip: &'a str,
}

pub fn check_row(ui: &mut Ui, on: bool, label: &str) -> Response {
    let words = Words {
        label,
        line: None,
        tooltip: "",
    };

    show(ui, on, words)
}

pub fn check_row_with_line(ui: &mut Ui, on: bool, texts: CheckRowTexts<'_>) -> Response {
    let words = Words {
        label: texts.label,
        line: Some(texts.line),
        tooltip: texts.full,
    };

    let response = show(ui, on, words);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_description(texts.full));
    response
}

fn show(ui: &mut Ui, on: bool, words: Words<'_>) -> Response {
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };

    // Outside a card row the fill reaches into the margin, so the box
    // lines up with the column. A card row paints its own fill.
    let inside = in_card_row(ui);

    // A card row pads itself, so the row only needs the room of its text.
    let height = match (inside, words.line.is_some()) {
        (true, with_line) => text_height(ui, with_line),
        (false, true) => HEIGHT_WITH_LINE,
        (false, false) => CHECK_ROW_HEIGHT,
    };

    let bleed = if inside { 0.0 } else { PADDING_X };
    let row = painted_row(ui, height, sense, bleed);
    let mut response = row.response.clone();
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on, words.label));
    if !words.tooltip.is_empty() {
        response = response.on_hover_text(words.tooltip);
    }

    // egui leaves the focus where it was, and Tab would go on from there.
    if response.clicked() {
        response.request_focus();
    }

    let visible = ui.is_rect_visible(row.response.rect);

    // A second, wider fill inside a card row's own would nest two.
    if visible && enabled && !inside {
        row.paint_fill(ui);
    }

    let was_cut = visible && paint(ui, &row, on, words);

    // A row with its own tooltip says more than the label already.
    if was_cut && words.tooltip.is_empty() {
        response = response.on_hover_text(words.label);
    }

    response
}

fn text_height(ui: &Ui, with_line: bool) -> f32 {
    let label = text_line_height(ui, Weight::Medium, BODY);
    let height = if with_line {
        label
            + tokens::current(ui.ctx()).sizes.tight_gap
            + text_line_height(ui, Weight::Regular, SMALL)
    } else {
        label
    };

    height.max(BOX)
}

/// Draws the row. Returns whether the label was cut to fit.
fn paint(ui: &Ui, row: &PaintedRow, on: bool, words: Words<'_>) -> bool {
    let rect = row.content;
    let tokens = tokens::current(ui.ctx());

    let mid = rect.center().y;
    let slot = Rect::from_center_size(pos2(rect.left() + BOX / 2.0, mid), vec2(BOX, BOX));
    let fill = box_fill(&tokens, on, Pointer::of_keyboard(ui, &row.response));
    let painter = ui.painter();
    let square = Rect::from_center_size(slot.center(), vec2(SQUARE, SQUARE));
    let shadow = Shadow {
        offset: [0, 1],
        blur: if on { 4 } else { 2 },
        spread: 0,
        color: tokens.control_shadow,
    };

    painter.add(shadow.as_shape(square, CHECK_RADIUS));
    painter.rect_filled(square, CHECK_RADIUS, fill);
    if !on {
        painter.rect_stroke(
            square,
            CHECK_RADIUS,
            Stroke::new(1.0, tokens.card_outline),
            StrokeKind::Inside,
        );
    }

    paint_top_light(painter, square, CHECK_RADIUS);

    if on {
        let path = mark(square);
        let under = mark(square.translate(vec2(0.0, 1.0)));
        painter.line(under.to_vec(), Stroke::new(2.0, mark_shadow(&tokens)));
        painter.line(path.to_vec(), Stroke::new(2.0, tokens.on_tint));
    }

    let text_left = slot.right() + GAP;
    let room = (rect.right() - text_left).max(0.0);
    let label = rich(ui, words.label, Weight::Medium, BODY, tokens.text);
    let galley = cut(ui, label, room);
    let was_cut = galley.elided;
    if let Some(line) = words.line {
        let detail = cut(
            ui,
            rich(ui, line, Weight::Regular, SMALL, tokens.secondary),
            room,
        );

        let gap = tokens.sizes.tight_gap;
        let top = mid - (galley.size().y + gap + detail.size().y) / 2.0;
        let below = top + galley.size().y + gap;
        painter.galley(pos2(text_left, top), galley, tokens.text);
        painter.galley(pos2(text_left, below), detail, tokens.secondary);
    } else {
        painter.galley(
            pos2(text_left, mid - galley.size().y / 2.0),
            galley,
            tokens.text,
        );
    }

    row.paint_ring(ui);
    was_cut
}

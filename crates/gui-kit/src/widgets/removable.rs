//! A tag with its own remove button inside, for a list someone edits
//! piece by piece, such as kernel parameters.

use egui::{Align, Layout, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};

use super::chip::{CHIP_RADIUS, TAG_HEIGHT, TAG_SCALE, cut_tag, paint_chip, parameter_width};
use super::focus::focus_from_keyboard;
use super::press::{Pointer, describe_button, first_click, item_fill};
use super::text::cut;
use super::{Tone, rich};
use crate::fonts::Weight;
use crate::ui_ext::icon_image;
use crate::{icons, tokens};

/// The remove button's square, the smallest target a pointer hits well.
const TARGET: f32 = 24.0;
/// Room around the target inside the tag.
const INSET: f32 = 2.0;
const PADDING_X: f32 = 8.0;
pub const GLYPH: f32 = 12.0;

/// A [`tag`](super::tag) for a parameter that stays, with a small lock
/// before it, the same height as a [`removable_tag`].
///
/// The two are one piece on a wrapped line, never wider than the line. A
/// longer `text` is cut.
pub fn locked_tag(ui: &mut Ui, text: &str) -> Response {
    let secondary = tokens::current(ui.ctx()).secondary;
    let before = GLYPH + ui.spacing().item_spacing.x;
    let room = ui.max_rect().width() - before;
    let width = before + parameter_width(ui, text).min(room);
    let line = Layout::left_to_right(Align::Center);
    ui.allocate_ui_with_layout(vec2(width, TAG_HEIGHT), line, |ui| {
        let lock = icon_image(ui, icons::OBJECT_LOCKED, secondary);
        ui.add(lock.fit_to_exact_size(vec2(GLYPH, GLYPH)));
        cut_tag(ui, text, room)
    })
    .inner
}

/// A small lock, `name` on hover and for screen readers, for a row that a
/// password guards: the words stay out of the row's line.
pub fn lock_mark(ui: &mut Ui, name: &str) -> Response {
    let secondary = tokens::current(ui.ctx()).secondary;
    let lock = icon_image(ui, icons::OBJECT_LOCKED, secondary);
    ui.add(lock.fit_to_exact_size(vec2(GLYPH, GLYPH)))
        .accessible_name(name)
        .on_hover_text(name)
}

/// `text` on a tag with a remove cross named `name`, cut where the tag
/// would be wider than its line. Returns the cross's response.
pub fn removable_tag(ui: &mut Ui, text: &str, name: &str) -> Response {
    let tokens = tokens::current(ui.ctx());
    let look = Tone::Neutral.look(&tokens);
    let ink = tokens.text;
    let around = PADDING_X + INSET + TARGET + INSET;
    let room = ui.max_rect().width() - around;
    let galley = cut(ui, rich(ui, text, Weight::Regular, TAG_SCALE, ink), room);
    let width = around + galley.size().x;
    let (rect, _) = ui.allocate_exact_size(vec2(width, TAG_HEIGHT), Sense::hover());

    let words = rect.with_max_x(rect.left() + PADDING_X + galley.size().x);
    let label = ui.interact(
        words,
        ui.next_auto_id().with(("removable", text)),
        Sense::hover(),
    );

    label.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));

    let label_id = label.id;
    if galley.elided {
        label.on_hover_text(text);
    }

    let cross_rect = egui::Rect::from_min_size(
        pos2(rect.right() - INSET - TARGET, rect.top()),
        vec2(TARGET, TARGET),
    );

    let cross = ui.interact(cross_rect, label_id.with("remove"), Sense::click());
    describe_button(ui, &cross, name);
    let cross = cross.on_hover_text(name);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        paint_chip(ui, rect, look);
        let focused = focus_from_keyboard(ui, &cross) && ui.is_enabled();
        if focused || cross.hovered() {
            let fill = if focused {
                tokens.focus_fill
            } else {
                item_fill(&tokens, false, Pointer::Hovered)
            };

            painter.rect_filled(cross_rect.shrink(INSET), CHIP_RADIUS, fill);
        }

        let at = pos2(
            rect.left() + PADDING_X,
            rect.center().y - galley.size().y / 2.0,
        );

        painter.galley(at, galley, ink);
        let glyph = if focused {
            tokens.on_focus
        } else {
            tokens.secondary
        };

        icon_image(ui, icons::WINDOW_CLOSE, glyph)
            .fit_to_exact_size(vec2(GLYPH, GLYPH))
            .paint_at(
                ui,
                egui::Rect::from_center_size(cross_rect.center(), vec2(GLYPH, GLYPH)),
            );
    }

    first_click(cross)
}

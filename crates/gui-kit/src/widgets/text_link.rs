//! Text that leads somewhere inside running text, such as a package name
//! in a list of dependencies, and the heading of a part that folds away,
//! such as a package's file list.

use std::sync::Arc;

use egui::{
    CornerRadius, Galley, Rect, Response, Role, Sense, Stroke, TextStyle, TextWrapMode, Ui,
    WidgetInfo, WidgetText, pos2, vec2,
};

use super::buttons::look::tool_fill;
use super::focus::focus_from_keyboard;
use super::press::Pointer;
use super::text::spoken_with_count;
use super::{line, rich};
use crate::fonts::{BODY, SMALL, Weight};
use crate::theme::RADIUS;
use crate::ui_ext::icon_image;
use crate::{icons, tokens};

/// How far a flat button's fill reaches past its text, so the letters do
/// not touch its edge. The text keeps its place in the line.
const FLAT_BLEED: egui::Vec2 = vec2(3.0, 1.0);

const CHEVRON_GAP: f32 = 6.0;
const CHEVRON: f32 = 14.0;

/// `text` in the accent text colour, underlined under the pointer and
/// focusable. `name` is what screen readers say, such as "Open gegl".
pub fn text_link(ui: &mut Ui, text: &str, name: &str) -> Response {
    wrapped_text_link(ui, text, name, f32::INFINITY)
}

/// [`text_link`] on as many lines as `text` needs at `width`, for words of
/// any length, such as a post's title.
pub fn wrapped_text_link(ui: &mut Ui, text: &str, name: &str, width: f32) -> Response {
    let ink = tokens::current(ui.ctx()).accent_text;
    let words = WidgetText::from(rich(ui, text, Weight::Medium, BODY, ink));
    let galley = words.into_galley(ui, Some(TextWrapMode::Wrap), width, TextStyle::Body);
    inline(ui, galley, name, Role::Link)
}

/// Text that acts here or leads to another place of the app, such as
/// "+3 more" or a package name.
///
/// A flat button in the accent text colour, which takes a tool button's
/// fill under the pointer. Links are for addresses outside the app.
pub fn text_button(ui: &mut Ui, text: &str, name: &str) -> Response {
    let ink = tokens::current(ui.ctx()).accent_text;
    let galley = line(ui, text, Weight::Medium, BODY, ink);
    inline(ui, galley, name, Role::Button)
}

fn inline(ui: &mut Ui, galley: Arc<Galley>, name: &str, role: Role) -> Response {
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(role, ui.is_enabled(), name));
    if !ui.is_rect_visible(rect) {
        return response;
    }

    if role == Role::Button {
        paint_text_button(ui, &response, galley);
    } else {
        let ink = tokens::current(ui.ctx()).accent_text;

        // The underline is the link's own sign of a pointer or a key on it, so
        // a click alone leaves it off.
        if response.hovered() || focus_from_keyboard(ui, &response) {
            for row in &galley.rows {
                let words = row.rect().translate(rect.min.to_vec2());
                let stroke = Stroke::new(1.0, ink);
                ui.painter()
                    .hline(words.x_range(), words.bottom() - 1.0, stroke);
            }
        }

        ui.painter()
            .galley_with_override_text_color(rect.min, galley, ink);
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The words `galley` of a [`text_button`] over the place of `response`.
pub(super) fn paint_text_button(ui: &Ui, response: &Response, galley: Arc<Galley>) {
    let tokens = tokens::current(ui.ctx());
    let rect = response.rect;
    let keyed = focus_from_keyboard(ui, response);
    let press = Pointer::of(response);
    if let Some(fill) = tool_fill(&tokens, press, keyed) {
        ui.painter()
            .rect_filled(rect.expand2(FLAT_BLEED), CornerRadius::same(RADIUS), fill);
    }

    let ink = if keyed && press == Pointer::Rest {
        tokens.on_focus
    } else {
        tokens.accent_text
    };

    ui.painter()
        .galley_with_override_text_color(rect.min, galley, ink);
}

/// A chevron and `title`, a button that folds the part under it.
/// Screen readers hear whether it is open.
pub fn disclosure(ui: &mut Ui, title: &str, open: bool) -> Response {
    folding(ui, title, None, open)
}

/// [`disclosure`] with a `count` after the title, dimmed as a
/// [`minor_heading`](super::minor_heading)'s.
pub fn counted_disclosure(ui: &mut Ui, title: &str, count: &str, open: bool) -> Response {
    folding(ui, title, Some(count), open)
}

fn folding(ui: &mut Ui, title: &str, count: Option<&str>, open: bool) -> Response {
    let tokens = tokens::current(ui.ctx());
    let gap = tokens.sizes.control_gap;
    let galley = line(ui, title, Weight::SemiBold, BODY, tokens.text);
    let number = count.map(|count| line(ui, count, Weight::Regular, SMALL, tokens.secondary));
    let number_width = number.as_ref().map_or(0.0, |number| gap + number.size().x);

    let size = vec2(
        CHEVRON + CHEVRON_GAP + galley.size().x + number_width,
        galley.size().y.max(CHEVRON),
    );

    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            ui.is_enabled(),
            spoken_with_count(title, count),
        )
    });
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_expanded(open));

    if !ui.is_rect_visible(rect) {
        return response;
    }

    let mid = rect.center().y;
    let keyed = focus_from_keyboard(ui, &response);
    if keyed {
        ui.painter().rect_filled(
            rect.expand2(FLAT_BLEED),
            CornerRadius::same(RADIUS),
            tokens.focus_fill,
        );
    }

    let chevron = Rect::from_center_size(
        pos2(rect.left() + CHEVRON / 2.0, mid),
        vec2(CHEVRON, CHEVRON),
    );

    let (words, minor) = if keyed {
        (tokens.on_focus, tokens.on_focus)
    } else {
        (tokens.text, tokens.secondary)
    };

    let ink = if response.hovered() { words } else { minor };

    let glyph = if open { icons::GO_DOWN } else { icons::GO_NEXT };

    icon_image(ui, glyph, ink).paint_at(ui, chevron);

    let at = pos2(chevron.right() + CHEVRON_GAP, mid - galley.size().y / 2.0);
    let title_right = at.x + galley.size().x;
    ui.painter()
        .galley_with_override_text_color(at, galley, words);

    if let Some(number) = number {
        let count_at = pos2(title_right + gap, mid - number.size().y / 2.0);
        ui.painter()
            .galley_with_override_text_color(count_at, number, minor);
    }

    response
}

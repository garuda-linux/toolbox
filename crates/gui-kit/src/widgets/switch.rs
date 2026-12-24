//! An on/off switch, the control of every toggle row. It draws the QQC2
//! desktop style's switch in Darkly colours: a track in the line edit's
//! colours with the solid highlight over the part the knob has passed, and
//! a knob in the field colour. It speaks as a check box, so screen readers
//! announce its state.

use egui::{
    Color32, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use toolbox_plan::Toggle;

use super::focus::focus_from_keyboard;
use crate::motion;
use crate::theme::GRID_UNIT;
use crate::tokens::{self, FRAME_CONTRAST, Tokens, mix};

/// `SwitchIndicator.qml` of qqc2-desktop-style: as tall as Kirigami's
/// grid unit and twice as wide.
pub(super) const SIZE: Vec2 = vec2(2.0 * GRID_UNIT, GRID_UNIT);
/// `floor(height / 6)` above and below the track.
const TRACK_MARGIN: f32 = 3.0;
/// The knob is as tall as the switch and round.
const KNOB_RADIUS: f32 = GRID_UNIT / 2.0;
/// Half the track's height, so its ends are round.
const TRACK_RADIUS: u8 = 6;

/// The caller flips `on` on a click.
pub fn switch(ui: &mut Ui, on: bool, name: &str) -> Response {
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };

    let (rect, response) = ui.allocate_exact_size(SIZE, sense);
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on, name));

    if ui.is_rect_visible(rect) {
        paint(ui, &response, on);
    }

    response
}

/// The track's fill and frame when `shown` is on, and with `lit` the frame in the
/// highlight. The highlight laid over a checked track is `accent_tint`.
pub(super) const fn track_colours(tokens: &Tokens, shown: Toggle, lit: bool) -> (Color32, Color32) {
    let track = tokens.input;
    let rim = if shown.is_on() || lit {
        tokens.accent
    } else {
        tokens.rim
    };

    (track, rim)
}

/// The knob's fill and frame. It takes the highlight when lit.
pub(super) fn knob_colours(tokens: &Tokens, lit: bool) -> (Color32, Color32) {
    let rim = if lit { tokens.accent } else { frame(tokens) };
    (tokens.field, rim)
}

fn frame(tokens: &Tokens) -> Color32 {
    mix(tokens.field, tokens.text, FRAME_CONTRAST)
}

fn paint(ui: &Ui, response: &Response, on: bool) {
    let enabled = ui.is_enabled();
    let tokens = tokens::current(ui.ctx());
    let rect = response.rect;

    // A flip the keyboard asked for jumps, a click slides.
    if motion::keyboard_marked(ui) {
        motion::settle(ui.ctx(), response.id, on);
    }

    let place = ui.ctx().animate_bool_responsive(response.id, on);
    let lit = enabled && (response.hovered() || focus_from_keyboard(ui, response));

    let (track, rim) = track_colours(&tokens, Toggle::from_on(on), lit);

    let track_rect = Rect::from_min_max(
        pos2(rect.left(), rect.top() + TRACK_MARGIN),
        pos2(rect.right(), rect.bottom() - TRACK_MARGIN),
    );

    let knob_left = egui::lerp(rect.left()..=(rect.right() - SIZE.y), place);
    let highlight = Rect::from_min_max(track_rect.min, pos2(knob_left + SIZE.y, track_rect.max.y));

    let painter = ui.painter();
    painter.rect(
        track_rect,
        TRACK_RADIUS,
        track,
        Stroke::new(1.0, rim),
        StrokeKind::Inside,
    );

    let colour = tokens.accent_tint.gamma_multiply(place);
    painter.rect_filled(highlight, TRACK_RADIUS, colour);

    let (knob, knob_rim) = knob_colours(&tokens, lit);
    let centre = pos2(knob_left + KNOB_RADIUS, rect.center().y);
    painter.circle(centre, KNOB_RADIUS - 0.5, knob, Stroke::new(1.0, knob_rim));
}

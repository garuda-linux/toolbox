//! Three pulsing dots for a short wait inline, where a skeleton has no
//! shape to take (Rerun's loading indicator). Screen readers hear a
//! progress indicator named by what is waited for.

use core::f32::consts::TAU;

use egui::{
    Color32, Rect, Response, Role, Sense, Shape, Stroke, TextStyle, Ui, WidgetInfo, pos2, vec2,
};

use super::line;
use super::mark_word::mark_and_word;
use crate::fonts::{BODY, Weight};
use crate::widgets::mark_word::LeadMark;
use crate::{motion, theme, tokens};

const DOTS: u8 = 3;
const SPEED: f32 = 1.2;
/// Three quarters of a turn, about egui's longest spinner arc.
const ARC: f32 = TAU * 0.75;
const ARC_POINTS: u8 = 24;
const ARC_WIDTH: f32 = 3.0;

pub fn loading_indicator(ui: &mut Ui, reason: &str) -> Response {
    let response = loading_dots(ui);
    response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, reason));
    response
}

/// The dots beside words that already say what is waited for, such as a
/// status tag. They carry no name, so a screen reader hears the words once.
pub(super) fn loading_dots(ui: &mut Ui) -> Response {
    let height = ui.text_style_height(&TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(dots_size(height), Sense::hover());
    paint_dots(ui, rect);
    response
}

/// The dots and `text` beside them, one node for screen readers.
pub fn loading_label(ui: &mut Ui, text: &str) -> Response {
    let tokens = tokens::current(ui.ctx());
    let height = ui.text_style_height(&TextStyle::Body);
    let galley = line(ui, text, Weight::Plain, BODY, tokens.secondary);
    mark_and_word(
        ui,
        LeadMark {
            mark: dots_size(height),
            gap: tokens.sizes.text_to_icon,
        },
        galley,
        None,
        Role::ProgressIndicator,
        text,
        paint_dots,
    )
}

fn dots_size(height: f32) -> egui::Vec2 {
    vec2(height * 1.6, height)
}

/// With less motion asked for, in a window the processor draws, or in a
/// minimized or covered one, an animation stands still and asks for no
/// frames.
fn stands_still(ui: &Ui) -> bool {
    let still = theme::reduced_motion(ui.ctx())
        || motion::drawn_by_cpu(ui.ctx())
        || !ui.input(motion::window_in_sight);

    if !still {
        ui.ctx().request_repaint_after(motion::SLOW_FRAME);
    }

    still
}

fn seconds(ui: &Ui) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::as_conversions,
        reason = "the phase only needs a float's precision"
    )]
    let time = ui.input(|input| input.time) as f32;
    time
}

/// An arc turning once a second, the busy face of a button, paced and
/// stilled as the dots are.
pub(super) fn paint_spinner(ui: &Ui, rect: Rect, ink: Color32) {
    if !ui.is_rect_visible(rect) {
        return;
    }

    let start = if stands_still(ui) {
        0.0
    } else {
        seconds(ui) * TAU
    };

    let radius = rect.size().min_elem() / 2.0 - 2.0;
    let points = (0..=ARC_POINTS)
        .map(|point| {
            let angle = (f32::from(point) / f32::from(ARC_POINTS)).mul_add(ARC, start);
            rect.center() + radius * vec2(angle.cos(), angle.sin())
        })
        .collect();

    ui.painter()
        .add(Shape::line(points, Stroke::new(ARC_WIDTH, ink)));
}

fn paint_dots(ui: &Ui, rect: Rect) {
    if !ui.is_rect_visible(rect) {
        return;
    }

    let still = stands_still(ui);
    let time = seconds(ui);
    let accent = tokens::current(ui.ctx()).accent;
    let radius = rect.height() / 7.0;
    let step = rect.width() / f32::from(DOTS);
    for dot in 0..DOTS {
        let phase = f32::from(dot).mul_add(-TAU / f32::from(DOTS), time * SPEED * TAU);
        let pulse = if still {
            1.0
        } else {
            0.5_f32.mul_add(phase.sin(), 0.5)
        };

        let center = pos2(
            (f32::from(dot) + 0.5).mul_add(step, rect.left()),
            rect.center().y,
        );

        let color = accent.gamma_multiply(0.65_f32.mul_add(pulse, 0.35));

        ui.painter().circle_filled(center, radius, color);
    }
}

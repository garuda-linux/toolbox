//! The rows of an open dropdown list and the colour strips before
//! their names.

use egui::style::ScrollAnimation;
use egui::{
    Align, Color32, Id, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::super::menu::{ITEM_INSET, item_height};
use super::super::press::{Pointer, item_fill, paint_item};
use super::super::roving::{Axes, Step, steps};
use super::super::text::cut;
use super::super::{mark_selected, rich};
use crate::fonts::{BODY, Weight};
use crate::tokens;

/// A colour strip before an option's name, three columns side by side.
pub(super) const SWATCH_WIDTH: f32 = 18.0;
const SWATCH_HEIGHT: f32 = 12.0;
pub(super) const SWATCH_GAP: f32 = 8.0;

/// The rows of an open list under the dropdown `pill`. `reveal` scrolls the
/// chosen one into view.
pub(super) fn options_in(
    list: &mut Ui,
    pill: Id,
    options: &[(&str, Option<[Color32; 3]>)],
    selected: Option<usize>,
    reveal: bool,
) -> Option<usize> {
    // A list highlight fills its whole cell, so rows touch.
    list.spacing_mut().item_spacing.y = 0.0;
    let before = swatch_room(options);
    let mut picked = None;
    let group = list.scope_id();
    let reached = reached(list, pill, options.len(), |index| group.with(index));
    for (index, &(option, swatch)) in options.iter().enumerate() {
        let chosen = Some(index) == selected;
        let row = option_row(list, group.with(index), option, chosen, (swatch, before));
        if reached == Some(index) {
            row.request_focus();
            row.scroll_to_me_animation(None, ScrollAnimation::none());
        }

        if chosen && reveal {
            row.scroll_to_me(Some(Align::Center));
        }

        if row.clicked() {
            picked = Some(index);
        }
    }

    // The close behaviour only hears the pointer. A pick from the
    // keyboard or a screen reader closes the list here.
    if picked.is_some() {
        list.close();
    }

    picked
}

/// The option this frame's keys move the focus to, from the one that holds
/// it or from the `pill`, which stands before the first.
///
/// egui's menus know no Home and End and take one step however many presses
/// a frame holds. Past an end the focus goes to the other, as in a menu.
fn reached(ui: &Ui, pill: Id, count: usize, item: impl Fn(usize) -> Id) -> Option<usize> {
    let focus = ui.memory(egui::Memory::focused)?;
    let from = (0..count).find(|&index| item(index) == focus);
    if count == 0 || ui.is_sizing_pass() || (from.is_none() && focus != pill) {
        return None;
    }

    let last = count - 1;
    steps(ui, Axes::Vertical)
        .into_iter()
        .fold(from, |at, step| {
            Some(match step {
                Step::First => 0,
                Step::Last => last,
                Step::Next => at.filter(|&at| at < last).map_or(0, |at| at + 1),
                Step::Previous => at.and_then(|at| at.checked_sub(1)).unwrap_or(last),
            })
        })
        .filter(|&to| from != Some(to))
}

/// The room the colour strips take before each name, none without strips.
pub(super) fn swatch_room(options: &[(&str, Option<[Color32; 3]>)]) -> f32 {
    if options.iter().any(|(_, swatch)| swatch.is_some()) {
        SWATCH_WIDTH + SWATCH_GAP
    } else {
        0.0
    }
}

/// Three colours side by side, outlined so a transparent one keeps its
/// place. `left` and `centre_y` place the strip.
pub(super) fn paint_swatch(ui: &Ui, left: f32, centre_y: f32, colours: [Color32; 3]) {
    let tokens = tokens::current(ui.ctx());
    let rect = Rect::from_min_size(
        pos2(left, centre_y - SWATCH_HEIGHT / 2.0),
        vec2(SWATCH_WIDTH, SWATCH_HEIGHT),
    );

    let column = SWATCH_WIDTH / 3.0;
    for (step, colour) in [0.0_f32, 1.0, 2.0].into_iter().zip(colours) {
        let part = Rect::from_min_size(
            pos2(step.mul_add(column, rect.left()), rect.top()),
            vec2(column, rect.height()),
        );

        ui.painter().rect_filled(part, 0.0, colour);
    }

    ui.painter().rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, tokens.outline),
        StrokeKind::Inside,
    );
}

/// A popup is opaque with the glass, so an entry under the pointer takes
/// `popup_hover`, a solid step over the popup, where a list item takes
/// `item_hover`. The chosen entry keeps the list item's fill.
fn option_fill(tokens: &tokens::Tokens, chosen: bool, pointer: Pointer) -> Color32 {
    if chosen || pointer == Pointer::Rest {
        item_fill(tokens, chosen, pointer)
    } else {
        tokens.popup_hover
    }
}

/// Too wide text is cut, shown whole on hover and to screen readers.
/// `before` is the list's [`swatch_room`], so names line up whether or
/// not their own option has colours.
fn option_row(
    ui: &mut Ui,
    id: Id,
    text: &str,
    chosen: bool,
    (swatch, before): (Option<[Color32; 3]>, f32),
) -> Response {
    let tokens = tokens::current(ui.ctx());
    let width = ui.available_width();
    let (_, rect) = ui.allocate_space(vec2(width, item_height(ui)));
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::ListBoxOption, true, text));
    mark_selected(ui, &response, chosen);

    let pointer = Pointer::of_keyboard(ui, &response);
    paint_item(ui, rect, option_fill(&tokens, chosen, pointer));

    if let Some(colours) = swatch {
        paint_swatch(ui, rect.left() + ITEM_INSET, rect.center().y, colours);
    }

    let room = ITEM_INSET.mul_add(-2.0, rect.width() - before).max(0.0);
    let ink = if chosen {
        tokens.selection_text
    } else {
        tokens.text
    };

    let galley = cut(ui, rich(ui, text, Weight::Regular, BODY, ink), room);
    let was_cut = galley.elided;
    let position = pos2(
        rect.left() + ITEM_INSET + before,
        rect.center().y - galley.size().y / 2.0,
    );

    ui.painter().galley(position, galley, ink);

    if was_cut {
        response.on_hover_text(text)
    } else {
        response
    }
}

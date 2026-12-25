//! Two texts side by side in wrapped monospace columns, as a merge tool
//! shows them. Lines both hold show in both columns. A change is a radio
//! group of its two sides, each side one radio button as large as its
//! lines with the mark in its gutter.

use std::fmt;
use std::sync::Arc;

use egui::{
    Align, AsIdSalt, Color32, Galley, Label, Layout, Rangef, Rect, Response, Role, Sense, Stroke,
    TextStyle, TextWrapMode, Ui, UiBuilder, WidgetInfo, WidgetText, pos2, vec2,
};

use super::focus::focus_from_keyboard;
use super::press::Pointer;
use super::segmented::{keyed, lock_arrows, segment, segment_id};
use super::{check, line, mono_small, rich};
use crate::fonts::{self, BODY, SMALL, Weight};
use crate::theme::{LARGE_SPACING, SMALL_SPACING};
use crate::tokens::{self, Tokens};

/// Darkly's radio button, as wide as its check box.
const RADIO: f32 = 16.0;
const RADIO_DOT: f32 = 3.0;
/// The room a column keeps at its left for the radio mark of a change, so
/// the lines of a change start where the unchanged ones do.
const GUTTER: f32 = LARGE_SPACING + RADIO + LARGE_SPACING;
/// The bar along the left edge of the chosen side.
const EDGE: f32 = 3.0;
/// The line between the columns with its room on both sides.
const BETWEEN: f32 = SMALL_SPACING + 1.0 + SMALL_SPACING;
const PAD_Y: f32 = SMALL_SPACING;

/// One side of a change: the value it stands for, its name as a radio
/// button and its lines.
#[derive(Clone, Copy, Debug)]
pub struct Side<'a, T> {
    pub value: T,
    pub label: &'a str,
    pub text: &'a str,
}

/// A change called `name`, with the side equal to `current` chosen.
#[derive(Clone, Copy, Debug)]
pub struct SidePick<'a, T> {
    pub name: &'a str,
    pub sides: [Side<'a, T>; 2],
    pub current: T,
}

/// The rows of two columns, added top to bottom.
pub struct Sides<'ui> {
    ui: &'ui mut Ui,
    columns: [Rangef; 2],
}

impl fmt::Debug for Sides<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sides")
            .field("columns", &self.columns)
            .finish_non_exhaustive()
    }
}

impl Sides<'_> {
    /// Two columns across the width `ui` has left, filled by `add`.
    pub fn show<R>(ui: &mut Ui, add: impl FnOnce(&mut Sides<'_>) -> R) -> R {
        ui.scope(|ui| {
            // The rows touch, so the line between the columns runs unbroken.
            ui.spacing_mut().item_spacing.y = 0.0;
            let across = ui.available_rect_before_wrap().x_range();
            let column = ((across.span() - BETWEEN) / 2.0).max(0.0).floor();
            let columns = [
                Rangef::new(across.min, across.min + column),
                Rangef::new(across.max - column, across.max),
            ];

            add(&mut Sides { ui, columns })
        })
        .inner
    }

    /// The names of the two texts above their columns.
    pub fn heading(&mut self, titles: [&str; 2]) {
        let tokens = tokens::current(self.ui.ctx());
        let height = self.ui.spacing().interact_size.y;
        let (row, _) = self.row(height, Sense::hover());

        for (title, column) in titles.into_iter().zip(self.columns) {
            let cell =
                Rect::from_x_y_ranges(Rangef::new(column.min + GUTTER, column.max), row.y_range());

            let builder = UiBuilder::new()
                .max_rect(cell)
                .layout(Layout::left_to_right(Align::Center));

            let mut child = self.ui.new_child(builder);
            let text = rich(&child, title, Weight::Bold, BODY, tokens.text);
            child.add(Label::new(text).truncate());
        }

        self.ui.painter().hline(
            row.x_range(),
            row.bottom() - 0.5,
            Stroke::new(1.0, tokens.outline),
        );
    }

    /// Lines both texts hold, in both columns.
    pub fn same(&mut self, text: &str) {
        let tokens = tokens::current(self.ui.ctx());
        let galley = self.galley(text);
        let (row, response) = self.row(galley.size().y, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, shown(text)));

        for column in self.columns {
            let at = pos2(column.min + GUTTER, row.top());
            self.ui
                .painter()
                .galley(at, Arc::clone(&galley), tokens.text);
        }

        self.divide(row, &tokens);
    }

    /// A line across both columns, such as the count of lines left out.
    pub fn note(&mut self, text: &str) {
        let tokens = tokens::current(self.ui.ctx());
        let galley = line(self.ui, text, Weight::Regular, SMALL, tokens.secondary);
        let (row, response) = self.row(2.0_f32.mul_add(PAD_Y, galley.size().y), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));

        let at = row.center() - galley.size() / 2.0;
        self.ui.painter().galley(at, galley, tokens.secondary);
    }

    /// A change as a radio group of its two sides. Returns the side clicked
    /// or moved to this frame.
    pub fn pick<T>(&mut self, salt: impl AsIdSalt, pick: SidePick<'_, T>) -> Option<T>
    where
        T: PartialEq + Copy,
    {
        let tokens = tokens::current(self.ui.ctx());
        let galleys = pick.sides.map(|side| self.galley(side.text));
        let tallest = galleys
            .iter()
            .map(|galley| galley.size().y)
            .fold(RADIO, f32::max);

        let (outer, _) = self.row(2.0_f32.mul_add(PAD_Y, tallest), Sense::hover());
        let builder = UiBuilder::new()
            .max_rect(outer)
            .id_salt(("sides", salt))
            .accessibility_role(Role::RadioGroup)
            .accessibility_label(pick.name);

        let group = self.ui.new_child(builder);
        let options = pick.sides.map(|side| (side.value, side.label));
        let (chosen, mut picked) = keyed(&group, &options, pick.current);

        let sides = pick.sides.into_iter().zip(galleys).zip(self.columns);
        for (index, ((side, galley), column)) in sides.enumerate() {
            let rect = Rect::from_x_y_ranges(column, outer.y_range());
            let is_chosen = chosen == Some(index);
            let id = segment_id(&group, side.label);
            let response = segment(&group, id, rect, side.label, is_chosen);
            group.ctx().accesskit_node_builder(response.id, |node| {
                node.set_description(shown(side.text));
            });

            paint_side(&group, &tokens, rect, &galley, (is_chosen, &response));

            if response.has_focus() {
                lock_arrows(&group, &response);
            }

            if response.gained_focus() {
                response.scroll_to_me(None);
            }

            if response.clicked() {
                picked = Some(side.value);
            }
        }

        self.divide(outer, &tokens);
        picked
    }

    fn row(&mut self, height: f32, sense: Sense) -> (Rect, Response) {
        let [left, right] = self.columns;
        self.ui
            .allocate_exact_size(vec2(right.max - left.min, height), sense)
    }

    fn divide(&self, row: Rect, tokens: &Tokens) {
        let [left, right] = self.columns;
        let middle = f32::midpoint(left.max, right.min);
        self.ui
            .painter()
            .vline(middle, row.y_range(), Stroke::new(1.0, tokens.outline));
    }

    /// `text` wrapped at a column's room for lines. The colour comes when
    /// it is painted, as a side's depends on the pick.
    fn galley(&self, text: &str) -> Arc<Galley> {
        let [column, _] = self.columns;
        let width = (column.span() - GUTTER - LARGE_SPACING).max(0.0);
        let text = mono_small(self.ui, shown(text), Color32::PLACEHOLDER);

        WidgetText::from(text).into_galley(
            self.ui,
            Some(TextWrapMode::Wrap),
            width,
            TextStyle::Monospace,
        )
    }
}

/// Lines without the break that ends the last one, which would show as an
/// empty line.
fn shown(text: &str) -> &str {
    text.strip_suffix('\n').unwrap_or(text)
}

/// Both sides lie on a wash, so a change stands out from the lines around
/// it. The chosen side has the accent bar and the text colour, the other
/// one secondary text. The keyboard's focus fills the side, as it fills a
/// tab.
fn paint_side(
    ui: &Ui,
    tokens: &Tokens,
    rect: Rect,
    galley: &Arc<Galley>,
    (chosen, response): (bool, &Response),
) {
    let focused = focus_from_keyboard(ui, response);
    let pointer = Pointer::of(response);
    let shapes = ui.painter();

    let wash = tokens.change_wash();
    let fill = if focused {
        tokens.focus_fill
    } else {
        wash.fill
    };

    shapes.rect_filled(rect, 0.0, fill);
    if !focused && !chosen && pointer.is_under() {
        shapes.rect_filled(rect, 0.0, tokens.item_hover);
    }

    if chosen {
        let bar = Rect::from_min_size(rect.min, vec2(EDGE, rect.height()));
        shapes.rect_filled(bar, 0.0, tokens.accent);
    }

    let first_line = ui
        .ctx()
        .fonts_mut(|faces| faces.row_height(&fonts::small_mono(ui.style())));

    let mark = pos2(
        rect.left() + GUTTER / 2.0,
        rect.top() + PAD_Y + first_line / 2.0,
    );

    shapes.circle_filled(mark, RADIO / 2.0, check::box_fill(tokens, chosen, pointer));
    if chosen {
        shapes.circle_filled(mark, RADIO_DOT, tokens.on_tint);
    } else {
        // The fill alone is lost on a light wash.
        shapes.circle_stroke(mark, (RADIO - 1.0) / 2.0, Stroke::new(1.0, wash.ink));
    }

    let ink = if focused {
        tokens.on_focus
    } else if chosen {
        tokens.text
    } else {
        wash.ink
    };

    let at = pos2(rect.left() + GUTTER, rect.top() + PAD_Y);
    shapes.galley(at, Arc::clone(galley), ink);
}

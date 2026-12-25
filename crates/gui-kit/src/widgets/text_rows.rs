//! Names one per line in a box that scrolls on its own, for a list too long
//! to lay out whole, such as the packages that require a library.

use core::ops::Range;

use egui::{CursorIcon, Id, Rect, Role, ScrollArea, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2};

use super::focus::item_focus_line;
use super::list::span::points;
use super::page_keys::show_paged_rows;
use super::rich;
use super::roving::{self, Axes, Roving, Setup};
use super::text::cut;
use super::text_link::paint_text_button;
use crate::fonts::{self, BODY, Weight};
use crate::theme::{show_scroll_rows, shows_new_subject};
use crate::tokens;

#[cfg(test)]
mod tests;

/// A row is the text line plus this, as an item row is.
const ROW_PADDING: f32 = 6.0;

/// A dialog keeps so many rows in a window too low for the words around them.
const LEAST_ROWS: f32 = 5.0;

#[derive(Clone, Copy, Debug)]
pub enum TextRow<'a> {
    /// Acts on a press, as a [`text_button`](super::text_button) does.
    Button(&'a str),
    Plain(&'a str),
}

/// The rows share one Tab stop. Up, Down, Home and End move it.
#[derive(Clone, Copy, Debug)]
pub struct TextRows<'a> {
    /// Tells the box apart from the others of the page.
    pub salt: &'a str,
    /// What the rows belong to. Another subject starts at its top.
    pub subject: &'a str,
    /// What screen readers call the box.
    pub name: &'a str,
    pub max_height: f32,
}

impl TextRows<'_> {
    /// Lays out only those of the `count` rows that are in sight. Returns
    /// the index of the row that was pressed.
    pub fn show<'row>(
        self,
        ui: &mut Ui,
        count: usize,
        row: impl Fn(usize) -> TextRow<'row>,
    ) -> Option<usize> {
        if count == 0 {
            return None;
        }

        let mut area = ScrollArea::vertical()
            .id_salt(self.salt)
            .auto_shrink([false, true])
            .max_height(self.max_height);

        if shows_new_subject(ui, self.salt, self.subject) {
            area = area.vertical_scroll_offset(0.0);
        }

        let group = ui.make_persistent_id((self.salt, self.subject));
        let setup = Setup {
            rest: None,
            axes: Axes::Vertical,
        };

        let roving = Roving::read(ui, group, count, |index| group.with(index), setup);
        let font = fonts::font(ui.style(), Weight::Medium, BODY);
        let height = ui.fonts_mut(|fonts| fonts.row_height(&font)) + ROW_PADDING;

        let dialog = ui.memory(egui::Memory::top_modal_layer);
        let in_dialog = dialog == Some(ui.layer_id());
        if in_dialog {
            area = area.min_scrolled_height(height * LEAST_ROWS);
        }

        let named = UiBuilder::new()
            .accessibility_role(Role::List)
            .accessibility_label(self.name);

        ui.scope_builder(named, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let rows = |list: &mut Ui, shown: Range<usize>| {
                let lines = list.max_rect();
                let first = points(shown.start);
                let top = |index| height.mul_add(points(index) - first, lines.top());

                // The Tab stop is drawn out of sight too, so a key that moves
                // it there brings it into view.
                let stop = roving.stop();
                let above = (stop < shown.start).then_some(stop);
                let below = (stop >= shown.end).then_some(stop);
                let mut pressed = None;
                for index in above.into_iter().chain(shown).chain(below) {
                    let slot = Rect::from_min_size(
                        pos2(lines.left(), top(index)),
                        vec2(lines.width(), height),
                    );

                    if show_row(list, slot, &roving, (group.with(index), index), row(index)) {
                        pressed = Some(index);
                    }
                }

                pressed
            };

            // On a page these keys scroll the page.
            if in_dialog {
                show_paged_rows(ui, area, height, count, rows).inner
            } else {
                show_scroll_rows(ui, area, height, count, rows).inner
            }
        })
        .inner
    }
}

/// Returns whether the row was pressed.
fn show_row(
    ui: &Ui,
    slot: Rect,
    roving: &Roving,
    (id, index): (Id, usize),
    row: TextRow<'_>,
) -> bool {
    let tokens = tokens::current(ui.ctx());
    let is_stop = roving.is_stop(index);
    let (text, weight, ink, role, sense) = match row {
        TextRow::Button(text) => (
            text,
            Weight::Medium,
            tokens.accent_text,
            Role::Button,
            roving::sense(is_stop),
        ),
        TextRow::Plain(text) => {
            let sense = if is_stop {
                Sense::focusable_noninteractive()
            } else {
                Sense::hover()
            };

            (text, Weight::Regular, tokens.text, Role::Label, sense)
        }
    };

    let galley = cut(ui, rich(ui, text, weight, BODY, ink), slot.width());
    let left = pos2(slot.left(), slot.center().y - galley.size().y / 2.0);
    let words = Rect::from_min_size(left, galley.size());
    let response = ui.interact(words, id, sense);
    response.widget_info(|| WidgetInfo::labeled(role, ui.is_enabled(), text));
    roving.take(ui, index, id, &response);

    let whole = !galley.elided;
    match row {
        TextRow::Button(_) => paint_text_button(ui, &response, galley),
        TextRow::Plain(_) => {
            ui.painter().galley(words.min, galley, ink);
            item_focus_line(ui, &response, words, false);
        }
    }

    let clicked = response.clicked();
    let response = match row {
        TextRow::Button(_) => response.on_hover_cursor(CursorIcon::PointingHand),
        TextRow::Plain(_) => response,
    };

    if !whole {
        response.on_hover_text(text);
    }

    clicked
}

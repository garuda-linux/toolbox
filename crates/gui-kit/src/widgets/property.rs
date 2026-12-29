//! Rows of a label and its value, such as a kernel's version or a
//! network's address, after Rerun's property list items. The labels of one
//! list line up, and each value can be copied.

use std::fmt;
use std::sync::Arc;

use egui::{
    Align, Galley, Id, Label, Layout, Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use super::buttons::{SMALL_BUTTON, paint_small_button, push_height};
use super::press::describe_button;
use super::{line, rich};
use crate::fonts::{BODY, Weight};
use crate::{icons, toasts, tokens};

#[derive(Clone, Copy)]
pub struct PropertyTexts<'a> {
    /// The copy button's name for a row's label, such as "Copy Kernel".
    pub copy: &'a dyn Fn(&str) -> String,
    /// The note a copy raises.
    pub copied: &'a str,
}

impl fmt::Debug for PropertyTexts<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PropertyTexts")
            .field("copied", &self.copied)
            .finish_non_exhaustive()
    }
}

/// The rows of one list, gathered before any is drawn so the label column
/// is measured first.
pub struct PropertyList<'a> {
    rows: Vec<Property<'a>>,
    ends_card: bool,
}

impl fmt::Debug for PropertyList<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PropertyList").finish_non_exhaustive()
    }
}

struct Property<'a> {
    label: &'a str,
    /// What the copy button copies, `None` for a value without text.
    copy: Option<&'a str>,
    value: Value<'a>,
}

enum Value<'a> {
    Text(&'a str),
    Widget(Box<dyn FnOnce(&mut Ui) + 'a>),
}

/// A row's laid out label and the width of the list's widest one.
struct Column {
    width: f32,
    /// The least height of the row.
    height: f32,
    galley: Arc<Galley>,
}

impl<'a> PropertyList<'a> {
    /// The list is the last of its card, so the last row ends with its text.
    /// The copy button's height would add to the card's padding.
    pub const fn ends_card(&mut self) {
        self.ends_card = true;
    }

    /// A row whose value is plain text, such as a name or a licence.
    pub fn row(&mut self, label: &'a str, value: &'a str) {
        self.rows.push(Property {
            label,
            copy: None,
            value: Value::Text(value),
        });
    }

    /// A row whose value someone pastes elsewhere, such as a version in a
    /// bug report, with a copy button.
    pub fn row_copied(&mut self, label: &'a str, value: &'a str) {
        self.rows.push(Property {
            label,
            copy: Some(value),
            value: Value::Text(value),
        });
    }

    /// A row whose value is a widget, which the row's label names for
    /// screen readers. `copy` is the text the copy button copies.
    pub fn row_with(
        &mut self,
        label: &'a str,
        copy: Option<&'a str>,
        value: impl FnOnce(&mut Ui) + 'a,
    ) {
        self.rows.push(Property {
            label,
            copy,
            value: Value::Widget(Box::new(value)),
        });
    }
}

/// How far a one-line fact's text sits above the middle of its row: each
/// row is as tall as the copy button, and its text starts at the top.
pub fn property_text_rise(ui: &Ui) -> f32 {
    ((SMALL_BUTTON - ui.text_style_height(&egui::TextStyle::Body)) / 2.0).max(0.0)
}

/// The rows `body` adds, their labels in one column as wide as the widest.
/// Without `texts` no value is copied, so no row gets a copy button.
pub fn property_list<'a>(
    ui: &mut Ui,
    texts: Option<PropertyTexts<'_>>,
    body: impl FnOnce(&mut PropertyList<'a>),
) {
    let mut list = PropertyList {
        rows: Vec::new(),
        ends_card: false,
    };

    body(&mut list);

    let tokens = tokens::current(ui.ctx());
    let labels: Vec<Arc<Galley>> = list
        .rows
        .iter()
        .map(|row| line(ui, row.label, Weight::Medium, BODY, tokens.secondary))
        .collect();

    let width = labels
        .iter()
        .map(|galley| galley.size().x)
        .fold(0.0_f32, f32::max);

    ui.spacing_mut().item_spacing.y = tokens.sizes.control_gap;
    let end = list.rows.len().saturating_sub(1);
    for (index, (row, galley)) in list.rows.into_iter().zip(labels).enumerate() {
        let height = if list.ends_card && index == end {
            0.0
        } else {
            SMALL_BUTTON
        };

        let column = Column {
            width,
            height,
            galley,
        };

        show_row(ui, index, column, row, texts);
    }
}

fn show_value(ui: &mut Ui, value: Value<'_>, caption: Id) {
    match value {
        Value::Text(text) => {
            // A label keeps its text as its value, so with the row's label
            // as its name a screen reader says both.
            let ink = tokens::current(ui.ctx()).text;
            let shown = ui.add(Label::new(rich(ui, text, Weight::Regular, BODY, ink)).wrap());
            shown.labelled_by(caption);
        }
        Value::Widget(show) => ui.label_inputs_by(caption, show),
    }
}

/// The label goes in after its value, which it names and whose line it
/// takes, so `caption` is the id the value was named by.
fn paint_caption(ui: &mut Ui, caption: Id, label: &str, galley: Arc<Galley>, at: Pos2) {
    let rect = Rect::from_min_size(at, galley.size());
    let response = ui.interact(rect, caption, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), label));
    ui.expand_to_include_rect(rect);

    let ink = tokens::current(ui.ctx()).secondary;
    ui.painter().galley(rect.min, galley, ink);
}

/// The width a value gets. Only a copied value gives up the copy button's
/// column, a plain one wraps at the list's edge.
fn value_room(ui: &Ui, copied: bool) -> f32 {
    let button = if copied {
        tokens::current(ui.ctx()).sizes.text_to_control + SMALL_BUTTON
    } else {
        0.0
    };

    (ui.available_width() - button).max(0.0)
}

fn show_row(
    ui: &mut Ui,
    index: usize,
    column: Column,
    row: Property<'_>,
    texts: Option<PropertyTexts<'_>>,
) {
    let tokens = tokens::current(ui.ctx());
    let Property { label, copy, value } = row;
    let copy = copy.zip(texts);
    let mut copy_button = None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let at = ui.cursor().min;

        // Rows may share a label, such as two addresses, so the row's place
        // is part of its id.
        let caption = ui.scope_id().with(("property-label", index, label));
        let widget = matches!(value, Value::Widget(_));
        ui.add_space(column.width + tokens.sizes.text_to_control);

        let room = value_room(ui, copy.is_some());
        let shown = ui
            .allocate_ui_with_layout(vec2(room, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(room);
                show_value(ui, value, caption);
            })
            .response
            .rect;

        // A control is taller than the label's text, so the label
        // centres on the control's line. Text starts on the label's.
        let first = shown.height().min(push_height(ui));
        let drop = if widget {
            ((first - column.galley.size().y) / 2.0).max(0.0)
        } else {
            0.0
        };

        // The button centres on the first line, as the label does.
        let line_middle = at.y + drop + column.galley.size().y / 2.0;
        paint_caption(ui, caption, label, column.galley, at + vec2(0.0, drop));

        if let Some((text, words)) = copy {
            ui.add_space(tokens.sizes.text_to_control);
            let alt = (words.copy)(label);
            let (slot, _) =
                ui.allocate_exact_size(vec2(SMALL_BUTTON, column.height), Sense::hover());

            let rect = Rect::from_center_size(
                pos2(slot.center().x, line_middle),
                Vec2::splat(SMALL_BUTTON),
            );

            let response = ui.interact(rect, caption.with("copy"), Sense::click());

            describe_button(ui, &response, &alt);

            copy_button = Some((rect, response.on_hover_text(alt), text, words.copied));
        } else {
            // A row without the button keeps its height, so every row
            // of the list is as tall.
            ui.allocate_exact_size(vec2(0.0, column.height), Sense::hover());
        }
    });

    let Some((rect, response, text, copied)) = copy_button else {
        return;
    };

    paint_small_button(ui, rect, &response, icons::EDIT_COPY);

    if response.clicked() {
        ui.ctx().copy_text(text.to_owned());

        toasts::raise(ui.ctx(), toasts::Kind::Info, copied);
    }
}

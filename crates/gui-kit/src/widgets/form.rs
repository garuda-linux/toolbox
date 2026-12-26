//! Kirigami's `FormLayout` for a dialog's fields: each label ends with a
//! colon at one line, and its control starts after that line.

#[cfg(test)]
mod tests;

use egui::{Align, Id, Label, Layout, Response, Ui, UiBuilder, vec2};

use super::{Tone, line, push_height, rich};
use crate::fonts::{BODY, SMALL, Weight};
use crate::tokens;

/// `control` after `label`, which gets its colon here: a text names the
/// field, and screen readers say it without the mark.
pub fn form_row<R>(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
    let tokens = tokens::current(ui.ctx());
    let text = format!("{label}:");
    let width = line(ui, &text, Weight::Regular, BODY, tokens.text).size().x;
    let column = column(ui, width);

    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(column, push_height(ui)),
            Layout::right_to_left(Align::Center),
            |ui| ui.label(rich(ui, &text, Weight::Regular, BODY, tokens.text)),
        );

        control(ui)
    })
    .inner
}

/// `below` under the controls, not under the labels.
pub fn under_form_control<R>(ui: &mut Ui, below: impl FnOnce(&mut Ui) -> R) -> R {
    let mut room = ui.available_rect_before_wrap();
    room.min.x += column(ui, 0.0) + ui.spacing().item_spacing.x;
    ui.scope_builder(UiBuilder::new().max_rect(room), below)
        .inner
}

/// The note under `field` of a form: its `problem`, else its `hint`, if any.
pub fn form_note(ui: &mut Ui, field: &Response, hint: &str, problem: Option<&str>) {
    if problem.is_some() || !hint.is_empty() {
        under_form_control(ui, |ui| field_note(ui, field, hint, problem));
    }
}

/// The note under `field` where no label stands before it: its `problem`,
/// else its `hint`, if any.
///
/// A problem looks as the note of a setting row does. Screen readers hear
/// the note as the field's description, and a problem once as a status
/// when it comes.
pub fn field_note(ui: &mut Ui, field: &Response, hint: &str, problem: Option<&str>) {
    let tokens = tokens::current(ui.ctx());
    let (note, weight, color) = problem
        .map_or((hint, Weight::Regular, tokens.secondary), |problem| {
            (problem, Weight::Medium, tokens.warning)
        });

    if note.is_empty() {
        return;
    }

    let shown = ui.add(Label::new(rich(ui, note, weight, SMALL, color)).wrap());
    ui.ctx()
        .accesskit_node_builder(field.id, |node| node.set_description(note));
    if problem.is_some() {
        super::banner::announce(ui, &shown, Tone::Warning, note);
    }
}

/// The width of the dialog's widest label so far. A wider one asks for
/// another pass, so no frame shows the labels at two lines.
fn column(ui: &Ui, width: f32) -> f32 {
    let id = Id::unique("toolbox_gui_kit::form::labels").with(ui.layer_id().id);
    let kept = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0);
    if width > kept {
        ui.data_mut(|data| data.insert_temp(id, width));

        ui.ctx()
            .request_discard("a form label is wider than its column");
    }

    kept.max(width)
}

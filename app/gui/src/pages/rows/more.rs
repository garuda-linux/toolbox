//! The ⋮ button at a row's right, which holds every action behind the
//! row's one visible button.
//!
//! A row shows the action most people want, Run now before Queue, and
//! keeps the rest here, so a card reads as a list of things rather than
//! a wall of buttons. A Danger action that asks first stays in the menu
//! and still asks.

use egui::{Response, Ui};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{menu_button, menu_item};

use crate::i18n;
use crate::i18n::Arg;

pub fn more(ui: &mut Ui, row: &str, items: impl FnOnce(&mut Ui)) -> Response {
    let alt = i18n::text_with(ui.ctx(), "row-more", &[("name", Arg::from(row))]);
    menu_button(ui, &alt, items)
}

/// One action of a ⋮ menu, labelled by the text `id` and resting while
/// not `enabled`. Returns whether it was clicked.
pub fn item(ui: &mut Ui, id: &str, enabled: bool) -> bool {
    let text = i18n::text(ui.ctx(), id);
    text_item(ui, &text, enabled)
}

pub fn text_item(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    ui.enabled_ui(enabled, |ui| menu_item(ui, text))
        .inner
        .clicked()
}

#[cfg(test)]
mod tests;

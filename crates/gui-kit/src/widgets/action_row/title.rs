//! The measures of a row's title.

use egui::Ui;

use crate::fonts::{self, BODY, Weight};

fn title_capital(ui: &Ui) -> std::sync::Arc<egui::Galley> {
    fonts::capital(ui, fonts::font(ui.style(), Weight::SemiBold, BODY))
}

/// The line height of the title, the text of a row's first line.
pub(super) fn title_line(ui: &Ui) -> f32 {
    title_capital(ui).size().y
}

/// Where the middle of a title's capitals lies below the top of the title's
/// line. The line box has room above the capitals, so half the capital's
/// height is not the middle.
pub(super) fn capital_middle(ui: &Ui) -> f32 {
    let capital = title_capital(ui);
    f32::midpoint(capital.mesh_bounds.top(), capital.mesh_bounds.bottom())
}

//! The kind of a painted button.

use egui::Pos2;
use egui::accesskit::Role;
use egui_kittest::Harness;
use toolbox_gui_kit::testing::fill_under;
use toolbox_gui_kit::tokens;
use toolbox_gui_kit::widgets::ButtonKind;

use super::rect_of;

/// How strongly the button `label` calls for a click, read from the fill
/// under its middle.
///
/// # Panics
///
/// When no single button is named `label` or nothing is drawn under it.
pub fn button_kind<S>(harness: &Harness<'_, S>, label: &str) -> ButtonKind {
    kind_at(harness, rect_of(harness, Role::Button, label).center())
}

/// How strongly the button drawn at `at` calls for a click, read from the
/// fill there. Danger draws as Soft (KDE has no red button), so it reads
/// as Soft here.
pub fn kind_at<S>(harness: &Harness<'_, S>, at: Pos2) -> ButtonKind {
    let fill = fill_under(harness, at);
    let tokens = tokens::current(&harness.ctx);
    if fill == Some(tokens.accent_tint) {
        ButtonKind::Accent
    } else if fill == Some(tokens.default_button) {
        ButtonKind::Primary
    } else if fill == Some(tokens.input) {
        ButtonKind::Soft
    } else {
        ButtonKind::Ghost
    }
}

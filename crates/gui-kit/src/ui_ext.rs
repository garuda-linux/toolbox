//! The widgets pages use, on [`egui::Ui`] as Rerun's `UiExt` does. Every
//! one has an accessible name, so Orca and kittest find it by its text.

#[cfg(test)]
mod tests;

use egui::{Color32, Image, InnerResponse, Response, Role, TextStyle, Ui, WidgetInfo, vec2};

use crate::icons::{self, Icon};
use crate::tokens::{self, Tokens};

/// An icon is this much taller than a line of body text, so it reads as
/// one with the text beside it.
pub(crate) const ICON_OVER_TEXT: f32 = 6.0;

pub trait UiExt {
    fn ui(&self) -> &Ui;
    fn ui_mut(&mut self) -> &mut Ui;

    fn tokens(&self) -> std::sync::Arc<Tokens> {
        tokens::current(self.ui().ctx())
    }

    /// [`Ui::add_enabled_ui`] that skips the disable when the ui is disabled
    /// already. egui multiplies the opacity of every disable, so a nested one
    /// would fade its content twice.
    fn enabled_ui<R>(&mut self, enabled: bool, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let ui = self.ui_mut();
        if enabled || !ui.is_enabled() {
            ui.scope(add)
        } else {
            ui.add_enabled_ui(false, add)
        }
    }

    /// `add` drawn at `opacity` of the ui's own, such as an entry half
    /// scrolled out of a list.
    fn faded<R>(&mut self, opacity: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.ui_mut()
            .scope(|ui| {
                ui.multiply_opacity(opacity);
                add(ui)
            })
            .inner
    }

    /// Pulsing dots with what is being waited for, one line tall.
    fn loading(&mut self, text: &str) -> Response {
        crate::widgets::loading_label(self.ui_mut(), text)
    }

    /// Names this ui a pane for screen readers, such as the sidebar. egui
    /// leaves every ui a nameless box, and a tree of those has no shape to
    /// find one's way by.
    fn name_pane(&self, name: &str) {
        self.ui()
            .response()
            .widget_info(|| WidgetInfo::labeled(Role::Pane, true, name));
    }
}

impl UiExt for Ui {
    fn ui(&self) -> &Ui {
        self
    }

    fn ui_mut(&mut self) -> &mut Ui {
        self
    }
}

/// `icon` from the desktop theme or bundled, sized to the body text.
pub(crate) fn icon_image(ui: &Ui, icon: Icon, tint: Color32) -> Image<'static> {
    let size = ui.text_style_height(&TextStyle::Body) + ICON_OVER_TEXT;
    let theme = icons::theme_in_use(ui.ctx());
    icon.image(ui.ctx(), theme.as_deref(), tint)
        .fit_to_exact_size(vec2(size, size))
}

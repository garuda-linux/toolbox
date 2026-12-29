use egui::Ui;
use toolbox_gui_kit::widgets::{
    ButtonKind, MIN_TEXT_WIDTH, PillButton, icon_button, icon_button_width, pass_focus,
    pill_width_with_icon,
};
use toolbox_gui_kit::{UiExt as _, icons};

use super::picture;

/// What the back button says and what screen readers call it.
#[derive(Debug)]
pub struct BackTexts {
    pub text: String,
    pub name: String,
    /// It takes the focus, as what had it is gone.
    pub focused: bool,
}

/// The details' back button, as Kirigami's: a flat button with the
/// previous page's name, or the icon alone where the title needs the room.
pub(super) struct Back<'a> {
    texts: &'a BackTexts,
    as_text: bool,
    pub(super) width: f32,
}

impl<'a> Back<'a> {
    pub(super) fn new(texts: &'a BackTexts, ui: &Ui, trailing: f32) -> Self {
        // The title's room as `PageHeader` leaves it: the picture leads the
        // title too, and a gap follows the button, the picture and the title.
        let gap = ui.tokens().sizes.text_to_control;
        let text_width = pill_width_with_icon(ui, &texts.text);
        let taken = text_width + picture::width(ui) + trailing;
        let room = (-gap).mul_add(3.0, ui.available_width() - taken);
        let as_text = room >= MIN_TEXT_WIDTH;
        let width = if as_text {
            text_width
        } else {
            icon_button_width()
        };

        Self {
            texts,
            as_text,
            width,
        }
    }

    pub(super) fn show(&self, ui: &mut Ui) -> bool {
        let BackTexts {
            text,
            name,
            focused,
        } = self.texts;

        let icon = icons::GO_PREVIOUS;
        let button = if self.as_text {
            PillButton::new(text, ButtonKind::Ghost)
                .icon(icon)
                .show(ui)
                .accessible_name(name)
        } else {
            icon_button(ui, icon, name)
        };

        if *focused {
            pass_focus(ui.ctx(), button.id);
        }

        button.clicked()
    }
}

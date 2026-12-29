//! What the details beside a list share: the heading with its picture,
//! button and Close, the line under it and the grid of facts.

mod back;
mod facts;
mod picture;

use std::borrow::Cow;

use back::Back;
pub use back::BackTexts;
use egui::{Align, Layout, Rect, Ui, vec2};
pub use facts::{Fact, Value, description, grid, web};
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, PageHeader, PillButton, Tone, icon_button, icon_button_width, pill_width, rich,
    status_dot,
};
use toolbox_gui_kit::{UiExt as _, icons};

use super::header;
use super::rows::package_action_name;
use crate::i18n;

/// The button that installs or removes what the details show.
#[derive(Debug)]
pub struct HeadingButton {
    pub text: Cow<'static, str>,
    pub kind: ButtonKind,
    pub enabled: bool,
}

/// The small line under the name, and the state after it as a dot and a word.
#[derive(Debug, Default)]
pub struct HeadingLine {
    pub text: Option<String>,
    pub state: Option<(Cow<'static, str>, Tone)>,
}

#[derive(Debug)]
pub struct Heading<'a> {
    pub title: &'a str,
    /// Where the details came from, `None` when nothing leads back.
    pub back: Option<BackTexts>,
    pub button: Option<HeadingButton>,
    /// Whether a read runs, for details that can be read again.
    pub reading: Option<bool>,
    /// Details beside the list close. In one column Back leaves them.
    pub closes: bool,
    pub line: HeadingLine,
}

/// What the reader pressed in a [`Heading`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Back,
    Button,
    Refresh,
    Close,
}

impl Heading<'_> {
    /// `paint` draws the picture before the name.
    pub fn show(self, ui: &mut Ui, paint: impl FnOnce(&Ui, Rect)) -> Option<Pressed> {
        let trailing = self.trailing_width(ui);
        let back = self
            .back
            .as_ref()
            .map(|texts| Back::new(texts, ui, trailing));

        let mut back_pressed = false;
        let mut pressed = None;
        ui.horizontal_top(|row| {
            row.vertical(|column| {
                let gap = column.tokens().sizes.text_to_control;
                let before = back.as_ref().map_or(0.0, |back| back.width + gap);
                let lead = before + picture::width(column);
                PageHeader::new(self.title, "")
                    .leading(lead, |leading| {
                        if let Some(back) = &back {
                            let height = leading.tokens().sizes.toolbar_height;
                            leading.allocate_ui_with_layout(
                                vec2(back.width, height),
                                Layout::left_to_right(Align::Center),
                                |slot| back_pressed = back.show(slot),
                            );

                            leading.add_space(gap);
                        }

                        picture::slot(leading, paint);
                    })
                    .trailing(trailing, |actions| pressed = self.actions(actions))
                    .show(column);

                self.line.show(column);
            });
        });

        back_pressed.then_some(Pressed::Back).or(pressed)
    }

    fn trailing_width(&self, ui: &Ui) -> f32 {
        let space = ui.spacing().item_spacing.x;
        let icons = u8::from(self.reading.is_some()) + u8::from(self.closes);
        let icons_width = match icons {
            0 => 0.0,
            count => f32::from(count).mul_add(icon_button_width() + space, -space),
        };

        // The row's item spacing follows the button before the card gap does.
        let button_width = self.button.as_ref().map_or(0.0, |button| {
            let after = if icons == 0 {
                0.0
            } else {
                space + ui.tokens().sizes.card_gap
            };

            pill_width(ui, &button.text) + after
        });

        button_width + icons_width
    }

    fn actions(&self, ui: &mut Ui) -> Option<Pressed> {
        let mut pressed = None;
        if let Some(button) = &self.button {
            if button.show(ui, self.title) {
                pressed = Some(Pressed::Button);
            }

            if self.reading.is_some() || self.closes {
                ui.add_space(ui.tokens().sizes.card_gap);
            }
        }

        if let Some(reading) = self.reading
            && header::read_again(ui, reading)
        {
            pressed = Some(Pressed::Refresh);
        }

        if self.closes {
            let name = i18n::text(ui.ctx(), "packages-close");
            if icon_button(ui, icons::WINDOW_CLOSE, &name).clicked() {
                pressed = Some(Pressed::Close);
            }
        }

        pressed
    }
}

impl HeadingButton {
    fn show(&self, ui: &mut Ui, title: &str) -> bool {
        let name = package_action_name(ui.ctx(), &self.text, title);
        ui.enabled_ui(self.enabled, |ui| {
            PillButton::new(&self.text, self.kind).named(&name).show(ui)
        })
        .inner
        .clicked()
    }
}

impl HeadingLine {
    fn show(&self, ui: &mut Ui) {
        if self.text.is_none() && self.state.is_none() {
            return;
        }

        let ink = ui.tokens().secondary;
        ui.horizontal(|ui| {
            if let Some(text) = &self.text {
                ui.label(rich(ui, text, Weight::Plain, SMALL, ink));
            }

            if let Some((word, tone)) = &self.state {
                status_dot(ui, word, *tone);
            }
        });
    }
}

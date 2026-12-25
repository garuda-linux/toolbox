use egui::{Context, Id, Label};

use super::answers::confirm_buttons_iconed;
use super::{Confirmation, DialogWidth, Modal};
use crate::icons::Icon;

/// The texts and look of a [`question`]. Every text is already
/// translated, gui-kit knows no languages.
#[derive(Clone, Copy, Debug)]
pub struct Question<'a> {
    pub title: &'a str,
    pub close: &'a str,
    pub body: &'a str,
    pub cancel: &'a str,
    pub confirm: &'a str,
    /// The affirmative answer's own icon, or the standard one of a danger button.
    pub icon: Option<Icon>,
}

/// What a [`question`] got this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Open,
    /// Over by Cancel, Close, Escape or a click beside it.
    Dismissed,
    Confirmed,
}

impl Asked {
    /// The question is over by any answer, so the caller stops asking.
    pub const fn is_done(self) -> bool {
        !matches!(self, Self::Open)
    }

    pub const fn is_confirmed(self) -> bool {
        matches!(self, Self::Confirmed)
    }
}

impl<'a> Question<'a> {
    /// A small question whose answer cannot be taken back, so its
    /// affirmative answer is a danger button with the standard icon.
    pub const fn danger(
        title: &'a str,
        close: &'a str,
        body: &'a str,
        cancel: &'a str,
        confirm: &'a str,
    ) -> Self {
        Self {
            title,
            close,
            body,
            cancel,
            confirm,
            icon: None,
        }
    }
}

pub fn question(ctx: &Context, id: Id, question: Question<'_>) -> Asked {
    let outcome = Modal::new(id, question.title)
        .title_bar(question.close)
        .width(DialogWidth::Small)
        .show_answered(
            ctx,
            |ui| _ = ui.add(Label::new(question.body).wrap()),
            |ui| confirm_buttons_iconed(ui, question.cancel, question.confirm, question.icon),
        );

    match outcome.inner {
        Some(Confirmation::Confirmed) => Asked::Confirmed,
        Some(Confirmation::Cancelled) => Asked::Dismissed,
        None if outcome.closed => Asked::Dismissed,
        None => Asked::Open,
    }
}

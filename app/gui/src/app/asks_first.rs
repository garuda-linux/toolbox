//! The question before Apply about what the queue would stop of the
//! session. The page asked about it already, but a change may also come from
//! the saved file, a command or another window, and the queue does not say
//! which.

use egui::{Context, Id};
use toolbox_core::features::services::{Answer, AsksFirst, asked_units};
use toolbox_gui_kit::icons;
use toolbox_gui_kit::widgets::{Asked, Question, question};

use super::App;
use super::apply_wait::ApplyWait;
use crate::i18n::changes::sentence;
use crate::i18n::{self, Arg};

impl App {
    /// The open question, if any. Its yes sends the plan, any other answer
    /// leaves the queue as it is.
    pub(super) fn ask_before_apply(&mut self, ctx: &Context) {
        let Some(focus) = self.apply_wait.question(self.queue.revision()) else {
            return;
        };

        let Ok(unasked) = self.queue.plan() else {
            self.apply_wait = ApplyWait::None;
            return;
        };

        let body = body(ctx, unasked.asks());
        let title = i18n::text(ctx, "changes-ask-title");
        let close = i18n::text(ctx, "dialog-close");
        let cancel = i18n::text(ctx, "common-cancel");
        let confirm = i18n::text(ctx, "changes-apply");
        let texts = Question {
            icon: Some(icons::DIALOG_OK_APPLY),
            ..Question::danger(&title, &close, &body, &cancel, &confirm)
        };

        match question(ctx, Id::unique("toolbox_gui::app::asks_first"), texts) {
            Asked::Open => {}
            Asked::Dismissed => self.apply_wait = ApplyWait::None,
            Asked::Confirmed => self.run_queue_plan(ctx, focus, Answer::Given),
        }
    }
}

/// What each change does, a line for each, and what that costs.
fn body(ctx: &Context, changes: &[AsksFirst]) -> String {
    let units = asked_units(changes);
    let shown = toolbox_text::joined(units.iter().copied());
    let args = [
        ("count", Arg::from(units.len())),
        ("unit", Arg::from(&shown)),
    ];

    let why = i18n::text_with(ctx, "services-ask-why", &args);
    let lines: Vec<String> = changes
        .iter()
        .map(|change| sentence(ctx, &change.summary))
        .collect();

    format!("{}\n\n{why}", lines.join("\n"))
}

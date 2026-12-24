//! The question before a restart, which Home and the Setup Assistant ask.

use egui::{Context, Id};
use toolbox_gui_kit::widgets::{Question, question};

use crate::command::HomeCommand;
use crate::i18n;
use crate::pages::PageContext;

/// Asks while `asking` is set and clears it once the question is over.
pub fn ask(ctx: &Context, context: &PageContext<'_>, asking: &mut bool) {
    // A plan started while the question was open: the restart waits.
    if context.busy {
        *asking = false;
    }

    if !*asking {
        return;
    }

    let title = i18n::text(ctx, "home-restart-question");
    let close = i18n::text(ctx, "dialog-close");
    let body = i18n::text(ctx, "home-restart-question-detail");
    let cancel = i18n::text(ctx, "common-cancel");
    let confirm = i18n::text(ctx, "home-restart-confirm");
    let texts = Question::danger(&title, &close, &body, &cancel, &confirm);

    let asked = question(ctx, Id::unique("toolbox_gui::restart"), texts);
    if asked.is_confirmed() {
        context.commands.send(HomeCommand::Restart);
    }

    if asked.is_done() {
        *asking = false;
    }
}

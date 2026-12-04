use egui::{Context, Id};
use toolbox_gui_kit::widgets::{Question, question};

use crate::command::{Command, CommandSender, UiCommand};
use crate::i18n;
use crate::i18n::Arg;

pub(super) fn ask_to_clear(
    ctx: &Context,
    count: usize,
    confirming: &mut Option<UiCommand>,
    commands: &CommandSender,
) {
    let title = i18n::text(ctx, "command-clear-changes");
    let close = i18n::text(ctx, "dialog-close");
    let body = i18n::text_with(
        ctx,
        "changes-remove-all-question",
        &[("count", Arg::from(count))],
    );

    let cancel = i18n::text(ctx, "changes-keep");

    let confirm = i18n::text_with(ctx, "changes-remove-all", &[("count", Arg::from(count))]);
    let texts = Question::danger(&title, &close, &body, &cancel, &confirm);

    let asked = question(ctx, Id::unique("toolbox_gui::changes::clear"), texts);
    if asked.is_confirmed() {
        commands.send(Command::Confirmed(UiCommand::ClearChanges));
    }

    if asked.is_done() {
        *confirming = None;
    }
}

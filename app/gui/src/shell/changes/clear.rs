use egui::{Context, Id};
use toolbox_gui_kit::widgets::{Question, question};

use super::Clear;
use crate::command::{Command, CommandSender, UiCommand};
use crate::i18n;
use crate::i18n::Arg;

pub(super) fn ask_to_clear(
    ctx: &Context,
    count: usize,
    clear: &mut Clear,
    commands: &CommandSender,
) {
    let counted = |id: &str| i18n::text_with(ctx, id, &[("count", Arg::from(count))]);
    let title = i18n::text(ctx, "changes-clear-title");
    let close = i18n::text(ctx, "dialog-close");
    let body = counted("changes-clear-question");
    let cancel = counted("changes-keep");
    let confirm = i18n::text(ctx, "changes-clear");
    let texts = Question::danger(&title, &close, &body, &cancel, &confirm);

    let asked = question(ctx, Id::unique("toolbox_gui::changes::clear"), texts);
    if asked.is_confirmed() {
        commands.send(Command::Confirmed(UiCommand::ClearChanges));
    }

    if asked.is_done() {
        *clear = Clear::Unasked;
    }
}

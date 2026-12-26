//! The offer under a failed step whose mirror lacked a package file: a
//! system update, with the same install again where the plan did no more.

use egui::Ui;
use toolbox_core::features::packages::mirror::MirrorRetry;

use super::warning_with_answer;
use crate::command::{CommandSender, ConsoleCommand};
use crate::console::{Console, Status};

/// Only once the plan ended, as the offer starts a new one.
pub(super) fn offer(ui: &mut Ui, console: &Console, commands: &CommandSender) {
    if console.status() == Status::Running {
        return;
    }

    let (text, answer) = match console.mirror_retry() {
        Some(MirrorRetry::Install(_)) => ("console-mirror-missing", "console-update-and-retry"),
        Some(MirrorRetry::Update) => ("console-mirror-missing-queued", "home-update-now"),
        None => return,
    };

    if warning_with_answer(ui, text, answer) {
        commands.send(ConsoleCommand::UpdateAndRetry);
    }
}

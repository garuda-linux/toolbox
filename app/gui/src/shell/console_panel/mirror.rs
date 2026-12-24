//! The offer under a failed install whose mirror lacked a package file:
//! one plan that updates the system and runs the same install again.

use egui::Ui;

use super::warning_with_answer;
use crate::command::{CommandSender, ConsoleCommand};
use crate::console::{Console, Status};

/// Only once the plan ended, as the offer starts a new one.
pub(super) fn offer(ui: &mut Ui, console: &Console, commands: &CommandSender) {
    if console.status() == Status::Running || console.mirror_retry().is_none() {
        return;
    }

    if warning_with_answer(ui, "console-mirror-missing", "console-update-and-retry") {
        commands.send(ConsoleCommand::UpdateAndRetry);
    }
}

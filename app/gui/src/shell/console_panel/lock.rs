//! The hint under a run that left pacman's database locked. A killed
//! pacman cannot remove its lock, and one that met the lock of another
//! run says no more than that.

use egui::Ui;

use super::warning_with_answer;
use crate::command::{CommandSender, UiCommand};
use crate::console::{Console, StepState};
use crate::page::PageId;

pub(super) fn hint(ui: &mut Ui, console: &Console, locked: bool, commands: &CommandSender) {
    let cut_off = console
        .steps()
        .iter()
        .any(|step| matches!(step.state, StepState::Failed(_) | StepState::Cancelled));

    if locked
        && cut_off
        && !console.running()
        && warning_with_answer(ui, "console-database-locked", "console-open-maintenance")
    {
        commands.send(UiCommand::Navigate(PageId::Maintenance));
    }
}

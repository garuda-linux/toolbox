//! A held reason for a read that failed, such as a dismissed password
//! prompt, says so with Read again. Without it Apply would wait until the
//! user found the page that reads the part.

use egui::{Id, Ui};
use toolbox_core::features::{GuardHold, ReadPart, ReadState};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{Tone, banner};

use super::Hold;
use crate::command::{AppCommand, Command, CommandSender, PackagesCommand, UsersCommand};
use crate::i18n;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldReason {
    Running,
    /// What runs applies nothing: a test, a log or an editor.
    OtherRun,
    FirstRead,
    /// The first read of the system failed, and no other comes by itself.
    FirstReadFailed,
    /// The build orders of the queued AUR packages are being read.
    Reading,
    /// A queued AUR build has no build order.
    Orders,
    /// A restored change waits for its guard.
    Guard(GuardHold),
}

impl HoldReason {
    pub const fn text_id(self) -> &'static str {
        match self {
            Self::Running => "changes-wait-running",
            Self::OtherRun => "changes-wait-other-run",
            Self::FirstRead => "changes-wait-read",
            Self::FirstReadFailed => "status-read-failed",
            Self::Reading => "changes-wait-reading",
            Self::Orders => "changes-wait-orders",
            Self::Guard(hold) => hold.text_id(),
        }
    }
}

/// The part whose read Read again started, so the banner stays while it
/// reads. Gone, the popover would shrink and jump for that time.
fn again_id() -> Id {
    Id::unique("toolbox_gui::changes::read_again")
}

/// The read that Read again starts for `reason`, none for a reason that
/// still waits on its own.
fn read_again(reason: HoldReason) -> Option<Command> {
    match reason {
        HoldReason::Guard(GuardHold::Part(ReadPart::Locks, ReadState::Failed)) => {
            Some(UsersCommand::Refresh.into())
        }
        HoldReason::Guard(GuardHold::Part(ReadPart::Aur, ReadState::Failed)) => {
            Some(PackagesCommand::Refresh.into())
        }
        HoldReason::Orders => Some(PackagesCommand::ReadOrders.into()),
        HoldReason::FirstReadFailed
        | HoldReason::Guard(GuardHold::AccountsUnread | GuardHold::SystemUnread) => {
            Some(AppCommand::ReadSystem.into())
        }
        HoldReason::Guard(GuardHold::Part(_, ReadState::Waiting) | GuardHold::System)
        | HoldReason::Running
        | HoldReason::OtherRun
        | HoldReason::FirstRead
        | HoldReason::Reading => None,
    }
}

const fn part(reason: HoldReason) -> Option<ReadPart> {
    match reason {
        HoldReason::Guard(GuardHold::Part(part, _)) => Some(part),
        HoldReason::Guard(
            GuardHold::AccountsUnread | GuardHold::SystemUnread | GuardHold::System,
        )
        | HoldReason::Running
        | HoldReason::OtherRun
        | HoldReason::FirstRead
        | HoldReason::FirstReadFailed
        | HoldReason::Reading
        | HoldReason::Orders => None,
    }
}

pub fn unread(ui: &mut Ui, hold: &Hold, commands: &CommandSender) {
    let part = part(hold.reason);
    let button = i18n::text(ui.ctx(), "common-read-again");
    if let Some(again) = read_again(hold.reason) {
        ui.add_space(ui.tokens().sizes.control_gap);
        if banner(ui, Tone::Warning, &hold.text, &[&*button])
            .value
            .is_some()
        {
            commands.send(again);
            if let Some(part) = part {
                ui.data_mut(|data| data.insert_temp(again_id(), part));
            }
        }

        return;
    }

    let Some(part) = part else {
        forget(ui.ctx());
        return;
    };

    if ui.data(|data| data.get_temp::<ReadPart>(again_id())) != Some(part) {
        return;
    }

    // The text of the failed read, with the button resting, so nothing
    // changes size and the popover holds still.
    let failed = GuardHold::Part(part, ReadState::Failed);
    let text = i18n::text(ui.ctx(), failed.text_id());
    ui.add_space(ui.tokens().sizes.control_gap);
    ui.enabled_ui(false, |ui| banner(ui, Tone::Warning, &text, &[&*button]));
}

/// Nothing holds Apply any more, so a later wait is a first read again.
pub fn forget(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<ReadPart>(again_id()));
}

#[cfg(test)]
mod tests;

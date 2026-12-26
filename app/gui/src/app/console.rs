//! What the app does with a choice in the Console's menu and with the
//! notes of the output's upload. The link goes to the clipboard as the
//! Diagnostics report's does, by the same setting.

use toolbox_core::features::maintenance::page::upgrader;
use toolbox_gui_kit::toasts;

use super::App;
use crate::command::ConsoleCommand;
use crate::console::ConsoleRefusal;
use crate::i18n;

impl App {
    pub(super) fn run_console(&mut self, ctx: &egui::Context, command: ConsoleCommand) {
        match command {
            ConsoleCommand::Share(text) => {
                if let Some(link) = &self.output_share {
                    link.share(self.console.share_mut(), text);
                }
            }
            ConsoleCommand::HideShare => self.console.share_mut().clear(),
            ConsoleCommand::ClearOutput => self.console.clear_output(),
            ConsoleCommand::UpdateAndRetry => self.update_and_retry(),
            ConsoleCommand::RestartApp => self.close_to_restart(ctx),
        }
    }

    /// The update syncs the databases with the mirror, with the upgrader
    /// the app uses everywhere else, then a lone install runs again.
    fn update_and_retry(&mut self) {
        let Some(retry) = self.console.mirror_retry().cloned() else {
            return;
        };

        let upgrader = upgrader(&self.seen, self.services.home.garuda_update());
        if self.run_at_once(retry.plan(upgrader)).is_none() {
            self.console.set_refusal(Some(ConsoleRefusal::Busy));
        }
    }

    pub(super) fn take_output_share(&mut self, ctx: &egui::Context) {
        let Some(link) = &self.output_share else {
            return;
        };

        let done = link.take(self.console.share_mut());
        let paste = self.console.share().paste();
        if let Some(paste) =
            paste.filter(|_| done && self.prefs.setup.settings.diagnostics.copy_to_clipboard)
        {
            ctx.copy_text(paste.link.to_string());

            self.toasts
                .add(toasts::Kind::Info, i18n::text(ctx, "share-link-copied"));
        }
    }
}

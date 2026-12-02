//! What the app does for the Config Files page: it shows the Console, and
//! runs the editor and the write in it. A cancel stops the editor.

use super::App;
use crate::apply::ApplyCommand;
use crate::command::ConfigsCommand;
use crate::configs::Act;
use crate::page_service::{Owner, PageService as _};

impl App {
    pub(super) const fn run_configs(&mut self, command: &ConfigsCommand) {
        match command {
            ConfigsCommand::ShowConsole => self.state.console_open = true,
            // The service takes these, see `hand_to_services`.
            ConfigsCommand::Refresh
            | ConfigsCommand::Open(_)
            | ConfigsCommand::Edit(_)
            | ConfigsCommand::View(_)
            | ConfigsCommand::CloseView
            | ConfigsCommand::Apply
            | ConfigsCommand::Reread
            | ConfigsCommand::Discard
            | ConfigsCommand::Dismiss => {}
        }
    }

    /// A plan the Console cannot take now is refused, as the apply service would.
    pub(super) fn act_configs(&mut self, ctx: &egui::Context, act: Act) {
        match act {
            Act::Run(plan) => {
                if !self.run_owned(plan, Owner::Configs) {
                    for next in self.services.configs.plan_refused() {
                        self.run_app(ctx, next);
                    }
                }
            }
            Act::Cancel => self.to_service(ApplyCommand::Cancel),
        }
    }
}

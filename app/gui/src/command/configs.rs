//! A click on the Config Files page. Rows are named by their key: the
//! catalog entry, or the entry and the file name of a folder's file.

use toolbox_core::features::configs::ConfigKey;

use super::{AppCommand, Command};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigsCommand {
    Refresh,
    Open(ConfigKey),
    Edit(ConfigKey),
    View(ConfigKey),
    CloseView,
    Apply,
    Reread,
    Discard,
    Dismiss,
    ShowConsole,
}

impl From<ConfigsCommand> for Command {
    fn from(command: ConfigsCommand) -> Self {
        Self::App(AppCommand::Configs(command))
    }
}

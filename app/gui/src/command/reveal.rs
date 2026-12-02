use toolbox_plan::PackageName;

use super::{AppCommand, Command};
use crate::pages::packages::Side;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reveal {
    Package { name: PackageName, side: Side },
    Packages { search: String, side: Side },
}

impl From<Reveal> for Command {
    fn from(reveal: Reveal) -> Self {
        Self::App(AppCommand::Reveal(reveal))
    }
}

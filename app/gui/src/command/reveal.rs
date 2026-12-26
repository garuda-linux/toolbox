use toolbox_plan::PackageName;

use super::{AppCommand, Command};
use crate::page::PageId;
use crate::pages::packages::Side;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reveal {
    Package {
        name: PackageName,
        side: Side,
    },
    Packages {
        search: String,
        side: Side,
    },
    /// The rows of `page` its search finds for `search`. The page is one
    /// [`crate::pages::Pages::reveal`] searches.
    Listed {
        page: PageId,
        search: String,
    },
    /// The switch on Settings that shows the packages of the AUR.
    AurSetting,
    /// The Failed chip over the system's services.
    FailedServices,
    /// The page of the guide in this file.
    Guide(String),
}

impl From<Reveal> for Command {
    fn from(reveal: Reveal) -> Self {
        Self::App(AppCommand::Reveal(reveal))
    }
}

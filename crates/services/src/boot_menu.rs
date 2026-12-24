//! Where the Boot page's read of the boot menu stands. Page state, so it
//! lives here and not in `toolbox-system`, which only reads the menu.

pub mod kept;
#[cfg(test)]
mod tests;

use toolbox_core::features::boot::FIRST_ENTRY;
use toolbox_core::{ChangeView, Summary, SummaryCode};
use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::{GrubMenu, PackageName};
use toolbox_system::MenuRead;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Menu {
    #[default]
    NotAsked,
    Loading,
    Read(MenuRead),
}

impl Menu {
    pub const fn known(&self) -> Option<&GrubMenu> {
        match self {
            Self::Read(MenuRead::Known(menu)) => Some(menu),
            Self::NotAsked
            | Self::Loading
            | Self::Read(
                MenuRead::SdBoot(_)
                | MenuRead::Missing
                | MenuRead::Refused(_)
                | MenuRead::Unknown(_)
                | MenuRead::Unreadable(_)
                | MenuRead::Cancelled,
            ) => None,
        }
    }

    pub const fn sdboot(&self) -> Option<&SdBootMenu> {
        match self {
            Self::Read(MenuRead::SdBoot(menu)) => Some(menu),
            Self::NotAsked
            | Self::Loading
            | Self::Read(
                MenuRead::Known(_)
                | MenuRead::Missing
                | MenuRead::Refused(_)
                | MenuRead::Unknown(_)
                | MenuRead::Unreadable(_)
                | MenuRead::Cancelled,
            ) => None,
        }
    }

    /// The id of `kernel`'s menu entry, `None` while unknown.
    pub fn kernel_entry(&self, kernel: &PackageName) -> Option<&str> {
        self.known()
            .and_then(|menu| menu.kernel_entry(kernel))
            .map(|entry| entry.id.as_str())
    }

    /// `views` with the title of the boot entry in place of the id a queued
    /// default is named by. An id stays while the menu is unknown, or where
    /// two entries share the title.
    pub fn name_defaults(&self, mut views: Vec<ChangeView>) -> Vec<ChangeView> {
        for view in &mut views {
            self.name_default(&mut view.summary);
        }

        views
    }

    /// The menu [`kept::keep`] wrote last, for a caller that may not read
    /// the menu itself. [`Self::NotAsked`] without one.
    pub fn kept() -> Self {
        kept::file()
            .and_then(|file| kept::read(&file))
            .map_or(Self::NotAsked, |menu| Self::Read(MenuRead::Known(menu)))
    }

    /// [`Self::name_defaults`] of one change.
    pub fn name_default(&self, summary: &mut Summary) {
        if summary.code == SummaryCode::GrubDefaultFirst
            && let Some(title) = self.grub_title(FIRST_ENTRY)
        {
            *summary = Summary::of(SummaryCode::GrubDefault, title);
            return;
        }

        let Some(id) = summary.values.first() else {
            return;
        };

        let title = if summary.code == SummaryCode::GrubDefault {
            self.grub_title(id)
        } else if summary.code == SummaryCode::LoaderDefault {
            self.loader_title(id)
        } else {
            None
        };

        if let Some(title) = title {
            summary.values = vec![title.to_owned()];
        }
    }

    fn grub_title(&self, id: &str) -> Option<&str> {
        let menu = self.known()?;
        let title = &menu.find(id)?.title;
        let entries = menu.entries.iter().filter(|entry| !entry.submenu);

        alone(entries.map(|entry| entry.title.as_str()), title.as_str())
    }

    fn loader_title(&self, default: &str) -> Option<&str> {
        let menu = self.sdboot()?;

        // A fallback image has the title of the image it stands in for, so
        // it keeps its id.
        let images = || menu.choosable().filter(|entry| !entry.is_fallback());
        let entry = images().find(|entry| {
            entry.id.as_str() == default || entry.default_pattern().as_str() == default
        })?;

        alone(
            images().map(|other| other.title.as_str()),
            entry.title.as_str(),
        )
    }
}

/// `title` where it names one entry only.
fn alone<'menu>(titles: impl Iterator<Item = &'menu str>, title: &'menu str) -> Option<&'menu str> {
    (titles.filter(|other| *other == title).count() == 1).then_some(title)
}

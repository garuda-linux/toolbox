use super::Pages;
use crate::command::Reveal;
use crate::page::PageId;

impl Pages {
    pub fn reveal(&mut self, reveal: &Reveal) {
        match reveal {
            Reveal::Package { name, side } => self.packages.reveal(name, *side),
            Reveal::Packages { search, side } => self.packages.search_for(search, *side),
            Reveal::Listed { page, search } => self.search_on(*page, search),
            Reveal::AurSetting => self.settings.reveal_aur(),
            Reveal::FailedServices => self.services.show_failed(),
            Reveal::Guide(file) => self.guide.show(file, None),
        }
    }

    fn search_on(&mut self, page: PageId, search: &str) {
        match page {
            PageId::Components => self.catalogs.components.page.search_for(search),
            PageId::Gaming => self.catalogs.gaming.page.search_for(search),
            PageId::SystemSettings => self.tweaks.toggles.search_for(search),
            PageId::Services => self.services.search_for(search),
            PageId::Configs => self.configs.search_for(search),
            PageId::Home
            | PageId::Setup
            | PageId::Discover
            | PageId::Packages
            | PageId::Kernels
            | PageId::Locales
            | PageId::Users
            | PageId::Network
            | PageId::Boot
            | PageId::Maintenance
            | PageId::BootRepair
            | PageId::Diagnostics
            | PageId::Settings
            | PageId::Guide
            | PageId::About => {}
        }
    }
}

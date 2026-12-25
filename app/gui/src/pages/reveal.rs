use super::Pages;
use crate::command::Reveal;

impl Pages {
    pub fn reveal(&mut self, reveal: &Reveal) {
        match reveal {
            Reveal::Package { name, side } => self.packages.reveal(name, *side),
            Reveal::Packages { search, side } => self.packages.search_for(search, *side),
            Reveal::AurSetting => self.settings.reveal_aur(),
            Reveal::FailedServices => self.services.show_failed(),
            Reveal::Guide(file) => self.guide.show(file, None),
        }
    }
}

use super::App;
use crate::command::Reveal;
use crate::page::PageId;

impl App {
    /// Starts the reads only their pages start otherwise.
    pub(super) fn open_palette(&mut self) {
        self.palette.open();
        self.services.packages.open();
        if self.prefs.setup.settings.packages.show_aur {
            self.services.packages.open_aur();
        }
    }

    pub(super) fn run_reveal(&mut self, ctx: &egui::Context, reveal: &Reveal) {
        if let Reveal::Package { name, side: _ } = reveal {
            self.services.packages.show(name);
        }

        self.pages.reveal(reveal);
        let page = match reveal {
            Reveal::Package { name: _, side: _ } | Reveal::Packages { search: _, side: _ } => {
                PageId::Packages
            }
            Reveal::Listed { page, search: _ } => *page,
            Reveal::AurSetting => PageId::Settings,
            Reveal::FailedServices => PageId::Services,
            Reveal::Guide(_) => PageId::Guide,
        };

        self.navigate(ctx, page);
    }
}

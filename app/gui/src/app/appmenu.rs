//! Keeps the global menu in step with the app.

use toolbox_plan::VariantArray as _;

use super::App;
use crate::appmenu::MenuState;
use crate::command::shortcuts::Dialog;
use crate::page::PageId;
use crate::{i18n, page_ui};

impl App {
    pub(super) fn follow_menu_bar(&mut self, ctx: &egui::Context) {
        let state = MenuState {
            language: i18n::language(ctx),
            page: self.state.page,
            listed: PageId::VARIANTS
                .iter()
                .copied()
                .filter(|page| page_ui::listed(ctx, *page))
                .collect(),
            sidebar_expanded: self.state.sidebar_expanded,
            console_open: self.state.console_open,
            queued: !self.queue.changes().is_empty(),
            queue_shown: self.pages.view(self.state.page).queue_shown(),
            zoom: self.state.zoom,
            dialog: ctx
                .memory(egui::Memory::top_modal_layer)
                .map(|_| Dialog::Other),
        };

        state.keep(ctx);
        if let Some(shown) = &mut self.menu_bar {
            shown.follow(state, |id| i18n::text(ctx, id).into_owned());
        }
    }
}

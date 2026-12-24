//! Every click waits in the queue. Apply edits `locale.gen`, runs
//! `locale-gen` once and sets the system language last.

mod empty;
mod list;
mod packs;
mod system;
#[cfg(test)]
mod tests;

use std::borrow::Cow;

use egui::Ui;
use strum::VariantArray as _;
use toolbox_core::features::locales::view::{list_unread, locales_known, packs_known};
use toolbox_core::features::locales::{Filter, PackOrder, Refusal};
use toolbox_gui_kit::widgets::{Tone, banner, empty_state, page_toolbar, toggle_chips};
use toolbox_gui_kit::{UiExt as _, icons};

use super::header::{TabText, TabbedIds, search, tabbed_header_reading};
use super::rows::{
    drop_refusal, first_read_failed, read_again_state, reading_lines, refused_page_banner,
    sort_select,
};
use super::{PageContext, PageView, plan_running};
use crate::command::LocaleCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::locales::{LocaleRefusal, Locales};
use crate::page::PageId;
use crate::refused::Shown;
use crate::snapshot::SnapshotRead;

/// Placeholder rows while the system is read, about as many locales as
/// fill a window.
const SKELETON_ROWS: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, strum::VariantArray)]
enum Tab {
    #[default]
    Locales,
    Packs,
}

impl TabText for Tab {
    fn text_id(self) -> &'static str {
        match self {
            Self::Locales => "locales-tab-locales",
            Self::Packs => "locales-tab-packs",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chip {
    Utf8,
    Enabled,
}

#[derive(Debug, Default)]
pub struct LocalesPage {
    tab: Tab,
    filter: Filter,
    order: PackOrder,
    locales: list::Rows,
    packs: packs::Rows,
    system: system::Choices,
}

impl PageView for LocalesPage {
    fn place(&self) -> u64 {
        super::place_of(&self.tab)
    }

    fn header(&mut self, ui: &mut Ui, context: &PageContext<'_>) -> bool {
        let ids = TabbedIds {
            title: "page-locales",
            subtitle: "page-locales-subtitle",
            tabs: "locales-tabs",
        };

        // The system's state is read again through the app, so Read again
        // spins on every refresh and before the first reading.
        let reading = match context.snapshot_read {
            SnapshotRead::Running => true,
            SnapshotRead::Idle => !context.probed,
            SnapshotRead::FirstFailed => false,
        };

        let now = (self.tab, reading);
        let done = tabbed_header_reading(ui, ids, Tab::VARIANTS, now, |ui| {
            // One search for both tabs, so the toolbar keeps its shape.
            // The toolbar waits for a list to search and sort, as the chips do.
            let listed = context.probed
                && list_unread(context.snapshot).is_none()
                && match self.tab {
                    Tab::Locales => locales_known(context.snapshot),
                    Tab::Packs => packs_known(context.snapshot),
                };

            page_toolbar(
                ui,
                self,
                |page, ui| {
                    ui.enabled_ui(listed, |ui| {
                        _ = search(
                            ui,
                            &mut page.filter.search,
                            "locales-search",
                            "locales-search-hint",
                        );
                    });
                },
                |page, ui| {
                    if page.tab == Tab::Packs {
                        ui.enabled_ui(listed, |ui| page.sort(ui));
                    }
                },
            );
        });

        if let Some(picked) = done.picked {
            self.tab = picked;
            let refused = context.service::<Locales>().refusal();
            drop_refusal(context, refused, PageId::Locales);
        }

        if done.refresh {
            context.commands.send(LocaleCommand::Refresh);
        }

        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let _ui = tracing::trace_span!("locales ui").entered();
        let refused = context.service::<Locales>().refusal().map(Worded);
        refused_page_banner(ui, context, refused.as_ref(), Tone::Error, PageId::Locales);
        plan_running(ui, context);

        // Which language packs there are goes by the enabled locales.
        if context.probed && list_failed(ui, context) {
            return;
        }

        match self.tab {
            Tab::Locales => self.locales(ui, context),
            Tab::Packs => self.packs(ui, context),
        }
    }
}

impl LocalesPage {
    fn locales(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let ctx = ui.ctx().clone();
        if !context.probed {
            if !first_read_failed(ui, context) {
                // The chips wait with the list, off and counting nothing.
                ui.enabled_ui(false, |ui| self.chips(ui));
                ui.add_space(ui.tokens().sizes.card_gap);
                reading_lines(ui, SKELETON_ROWS, "locales-reading");
            }

            return;
        }

        if !locales_known(context.snapshot) {
            // No locale.gen is how the system is made, not a failed read.
            empty_state(
                ui,
                icons::HELP_ABOUT,
                &i18n::text(&ctx, "locales-unavailable"),
                &i18n::text(&ctx, "locales-unavailable-detail"),
            );
            return;
        }

        system::show(ui, context, &mut self.system);
        ui.add_space(ui.tokens().sizes.card_gap);
        self.chips(ui);
        ui.add_space(ui.tokens().sizes.card_gap);

        let listed = list::rows(ui, context, &self.filter, &mut self.locales);
        if listed.items.is_empty() {
            empty::locales(ui, &mut self.filter, listed.found);
            return;
        }

        ui.enabled_ui(!context.busy, |ui| list::show(ui, context, &listed.items));
    }

    fn chips(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let (utf8, enabled) = (
            i18n::text(&ctx, "locales-filter-utf8"),
            i18n::text(&ctx, "locales-filter-enabled"),
        );

        let options = [(Chip::Utf8, &*utf8), (Chip::Enabled, &*enabled)];
        let filter = &self.filter;
        let flipped = toggle_chips(ui, "locales-filters", &options, |chip| match chip {
            Chip::Utf8 => filter.utf8_only,
            Chip::Enabled => filter.enabled_only,
        })
        .value;

        match flipped {
            Some(Chip::Utf8) => self.filter.utf8_only ^= true,
            Some(Chip::Enabled) => self.filter.enabled_only ^= true,
            None => {}
        }
    }

    fn packs(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let ctx = ui.ctx().clone();
        if !context.probed {
            if !first_read_failed(ui, context) {
                reading_lines(ui, SKELETON_ROWS, "locales-packs-reading");
            }

            return;
        }

        if !packs_known(context.snapshot) {
            let detail = i18n::text(&ctx, "locales-packs-unavailable-detail");
            unread(ui, context, "locales-packs-unavailable", &detail);
            return;
        }

        let listed = packs::rows(
            ui,
            context,
            (self.order, &self.filter.search),
            &mut self.packs,
        );

        let missing = listed.missing;
        let intro = if missing > 0 {
            i18n::text_with(
                &ctx,
                "locales-packs-intro",
                &[("count", Arg::from(missing))],
            )
        } else {
            i18n::text(&ctx, "locales-packs-intro-plain")
        };

        // Missing packs warn as the Kernels page's missing headers do.
        let tone = if missing > 0 {
            Tone::Warning
        } else {
            Tone::Neutral
        };

        let add = i18n::text(&ctx, "locales-packs-add-missing");
        let action = (missing > 0 && !context.busy).then_some(&*add);
        if banner(ui, tone, &intro, action.as_slice()).value == Some(0) {
            context.commands.send(LocaleCommand::AddMissingPacks {
                search: self.filter.search.clone(),
            });
        }

        ui.add_space(ui.tokens().sizes.card_gap);

        if listed.all == 0 {
            empty_state(
                ui,
                icons::PACKAGE,
                &i18n::text(&ctx, "locales-packs-none"),
                &i18n::text(&ctx, "locales-packs-none-detail"),
            );
            return;
        }

        if listed.items.is_empty() {
            let texts = ("locales-packs-no-match", "locales-packs-no-match-detail");
            empty::nothing(ui, texts, &mut self.filter);
            return;
        }

        ui.enabled_ui(!context.busy, |ui| packs::show(ui, context, &listed.items));
    }

    fn sort(&mut self, ui: &mut Ui) {
        let orders = [
            (PackOrder::Package, "locales-packs-sort-package"),
            (PackOrder::Program, "locales-packs-sort-program"),
            (PackOrder::Language, "locales-packs-sort-language"),
            (PackOrder::Selected, "locales-packs-sort-selected"),
        ];

        sort_select(ui, "locales-packs-sort", &orders, &mut self.order);
    }
}

/// A refusal over regional formats also names their `LC_*` lines, as
/// `$variables`.
struct Worded<'refused>(&'refused LocaleRefusal);

impl Shown for Worded<'_> {
    fn text_with<'a>(
        &'a self,
        ctx: &egui::Context,
        more: &[(&'static str, Arg<'a>)],
    ) -> Cow<'static, str> {
        let Refusal::Category(categories) = self.0.refusal else {
            return self.0.text_with(ctx, more);
        };

        let variables = categories.to_string();
        let mut args = more.to_vec();
        args.push(("variables", Arg::from(variables.as_str())));
        self.0.text_with(ctx, &args)
    }
}

/// The notice in place of either tab while a file of the locale list
/// could not be read. Returns whether it shows.
fn list_failed(ui: &mut Ui, context: &PageContext<'_>) -> bool {
    let Some(path) = list_unread(context.snapshot) else {
        return false;
    };

    let detail = i18n::text_with(
        ui.ctx(),
        "locales-unread-detail",
        &[("path", Arg::from(path))],
    );

    unread(ui, context, "locales-unread", &detail);
    true
}

/// A tab whose list could not be read: `id` above `detail`.
fn unread(ui: &mut Ui, context: &PageContext<'_>, id: &str, detail: &str) {
    let title = i18n::text(ui.ctx(), id);
    if read_again_state(ui, icons::HELP_ABOUT, &title, detail) {
        context.commands.send(LocaleCommand::Refresh);
    }
}

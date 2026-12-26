pub mod control;
mod empty;
mod entry;
mod lead;
mod listed;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::sync::Arc;

use egui::Ui;
pub use entry::{estimate, paint_glyph};
use lead::Pick;
pub use lead::{Lead, LeadChip};
pub use listed::{Listed, Steps};
use listed::{SectionChip, SectionRows};
use toolbox_catalog::{LoadProblem, SectionId};
use toolbox_core::features::search::Needle;
use toolbox_core::features::toggles::Refusal;
use toolbox_core::features::toggles::shown::{self as view, Tally};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::{
    Chip, Filter, RowHeights, RowList, Tone, banner, dimmed, filter_chips, no_banner, page_header,
    section_heading,
};
use toolbox_state::Snapshot;

use super::header::search;
use super::rows::{Look, first_read_failed_banner, read_again_banner};
use super::{PageContext, plan_running};
use crate::artwork::Artwork;
use crate::catalogs::CatalogId;
use crate::command::AppCommand;
use crate::desktop::icon_files::AppIcons;
use crate::i18n::Arg;
use crate::toggle_pages::ToggleRefusal;
use crate::{catalog_texts, i18n};

#[derive(Debug)]
pub struct TogglePage {
    catalog: CatalogId,
    title: &'static str,
    subtitle: &'static str,
    search: String,
    section: Option<Pick<SectionId>>,
    /// Its rows rest while a plan runs, see [`TogglePage::waiting_for_plans`].
    waits: bool,
    listed: RowCache<ListedKey, Listed>,
    leads: RowCache<LeadKey, Vec<LeadChip>>,
}

/// What the catalog's rows come from besides the search: the system, the
/// queue, whether it was read, the icon theme's pictures and the look.
type ListedKey = (Same<Snapshot>, u64, bool, Option<Same<AppIcons>>, Look);

/// What the lead chips come from besides the search: the lead data, read
/// from the system and the queue alone, and the look.
type LeadKey = (Same<Snapshot>, u64, Look);

impl TogglePage {
    pub const fn new(catalog: CatalogId, title: &'static str, subtitle: &'static str) -> Self {
        Self {
            catalog,
            title,
            subtitle,
            search: String::new(),
            section: None,
            waits: false,
            listed: RowCache::new(),
            leads: RowCache::new(),
        }
    }

    /// While a plan runs, the entries fade and their switches rest, and
    /// a banner says why.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub const fn waiting_for_plans(mut self) -> Self {
        self.waits = true;
        self
    }

    /// Searches every section for `text`.
    pub fn search_for(&mut self, text: &str) {
        text.clone_into(&mut self.search);
        self.section = None;
    }

    /// The search sits in the toolbar at the right, where KDE apps put it,
    /// and waits for the catalog's list, as the chips do.
    pub fn header(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let listed = context.catalogs.get(self.catalog).catalog.is_ok();
        let ctx = ui.ctx().clone();
        let width = ui.tokens().sizes.search_width;
        let text = &mut self.search;
        page_header(
            ui,
            &i18n::text(&ctx, self.title),
            &i18n::text(&ctx, self.subtitle),
            width,
            |ui| {
                ui.enabled_ui(listed, |ui| {
                    _ = search(ui, text, "toggles-search", "toggles-search");
                });
            },
        );
    }

    pub fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>, lead: Option<&Lead<'_>>) {
        let _ui = tracing::trace_span!("toggles ui").entered();
        let ctx = ui.ctx().clone();
        if self.waits {
            plan_running(ui, context);
        }

        first_read_failed_banner(ui, context);
        let query = Needle::new(&self.search);
        let listed = self.listed(ui, context, &query);
        let rest = (Same::of(context.snapshot), context.revision, Look::of(ui));
        let leads = self.leads.get(&[query.as_str()], rest, || {
            lead.map_or_else(Vec::new, |lead| (lead.chips)(&ctx, &query))
        });

        let unread = lead.map_or(0, |lead| lead.unread);
        notices(ui, context, listed.unknown + unread);
        let ready = context.catalogs.get(self.catalog).catalog.is_ok();
        ui.enabled_ui(ready, |ui| self.chips(ui, &leads, &listed.chips));
        ui.add_space(ui.tokens().sizes.filters_gap);

        let mut any = false;
        for chip in &*leads {
            if self
                .section
                .as_ref()
                .is_none_or(|picked| *picked == Pick::Lead(chip.id))
            {
                any |= lead.is_some_and(|lead| (lead.show)(ui, chip.id, &query));
            }
        }

        for section in &listed.sections {
            any |= self.section(ui, context, section, true);
        }

        if !any {
            let picked = self.section.as_ref().map(Pick::borrowed);
            let hidden = empty::elsewhere(picked, &leads, &listed.chips);
            let search = self.search.trim().to_owned();
            match empty::show(ui, &search, hidden.as_ref()) {
                Some(empty::Clear::Section) => self.section = None,
                Some(empty::Clear::Search) => self.search.clear(),
                None => {}
            }
        }
    }

    /// The catalog's sections, shared with the cache, so a frame that asks
    /// twice copies no title.
    pub fn steps(&mut self, ui: &mut Ui, context: &PageContext<'_>) -> Steps {
        Steps(self.listed(ui, context, &Needle::default()))
    }

    /// The notices and the rows of the section `id` alone, without its
    /// heading, which the wizard's step title replaces.
    pub fn show_section(&mut self, ui: &mut Ui, context: &PageContext<'_>, id: &SectionId) {
        let listed = self.listed(ui, context, &Needle::default());
        notices(ui, context, listed.unknown);
        if let Some(section) = listed.sections.iter().find(|section| section.id == *id) {
            self.section(ui, context, section, false);
        }
    }

    /// The catalog's sections that `query` matches, from the cache while
    /// nothing they come from changed. A broken catalog shows a banner
    /// and leaves the lead sections.
    fn listed(&mut self, ui: &mut Ui, context: &PageContext<'_>, query: &Needle) -> Arc<Listed> {
        let catalog = match &context.catalogs.get(self.catalog).catalog {
            Ok(catalog) => catalog,
            Err(problem) => {
                banner(ui, Tone::Warning, &problem_text(ui.ctx(), problem), &[]);
                ui.add_space(ui.tokens().sizes.card_gap);
                return Arc::default();
            }
        };

        let icons = context.service::<Artwork>().app_icons_identity();

        let rest = (
            Same::of(context.snapshot),
            context.revision,
            context.probed,
            icons,
            Look::of(ui),
        );

        self.listed.get(&[query.as_str()], rest, || {
            let _build = tracing::trace_span!("build rows").entered();
            let shown =
                view::sections(catalog, context.snapshot, context.changes, context.desktops);

            Listed::of(ui, context, self.catalog, &shown, query)
        })
    }

    fn chips(&mut self, ui: &mut Ui, leads: &[LeadChip], sections: &[SectionChip]) {
        let ctx = ui.ctx().clone();
        let all = i18n::text(&ctx, "toggles-all");
        let tally = leads
            .iter()
            .map(|lead| lead.tally)
            .chain(sections.iter().map(|chip| chip.tally))
            .sum();

        let read = sections.iter().all(|chip| chip.read) && leads.iter().all(|lead| lead.read);
        let all_count = shown_count(&ctx, tally, read);
        let every = Chip {
            id: Filter::All,
            title: &all,
            count: all_count.as_deref(),
        };

        let leads = leads.iter().map(|lead| Chip {
            id: Filter::Only(Pick::Lead(lead.id)),
            title: &lead.title,
            count: lead.count.as_deref(),
        });

        let sections = sections.iter().map(|chip| Chip {
            id: Filter::Only(Pick::Section(&chip.id)),
            title: chip.title.as_str(),
            count: Some(chip.count.as_str()),
        });

        let options: Vec<_> = core::iter::once(every)
            .chain(leads)
            .chain(sections)
            .collect();

        let current = Filter::from(self.section.as_ref().map(Pick::borrowed));
        if let Some(picked) = filter_chips(ui, "toggles-sections", &options, current) {
            self.section = Option::from(picked).map(Pick::owned);
        }
    }

    fn section(
        &self,
        ui: &mut Ui,
        context: &PageContext<'_>,
        section: &SectionRows,
        headed: bool,
    ) -> bool {
        if self
            .section
            .as_ref()
            .is_some_and(|picked| picked.borrowed() != Pick::Section(&section.id))
        {
            return false;
        }

        if headed {
            section_heading(ui, &section.title, &section.count);
            ui.add_space(ui.tokens().sizes.heading_gap);
        }

        let place = entry::Place {
            catalog: self.catalog,
            busy: self.waits && context.busy,
        };

        let heights = RowHeights::Measured {
            estimate: estimate(ui),
        };

        let _rows = tracing::trace_span!("rows").entered();
        RowList::new(&section.id, &section.title, heights).show(
            ui,
            &section.entries,
            |ui, row, state| {
                dimmed(ui, place.busy, |ui| {
                    entry::show(ui, context, place, row, state);
                });
            },
        );
        ui.add_space(ui.tokens().sizes.section_gap);

        true
    }
}

/// A catalog text in the user's language, else the catalog's English.
pub fn catalog_text(ctx: &egui::Context, catalog: CatalogId, id: &str, english: &str) -> String {
    i18n::text_or(ctx, &format!("catalog-{}-{id}", catalog.as_str()), english).into_owned()
}

fn problem_text(ctx: &egui::Context, problem: &LoadProblem) -> Cow<'static, str> {
    let reason = catalog_texts::files(ctx, problem);
    i18n::text_with(
        ctx,
        "toggles-problem-reason",
        &[("reason", Arg::from(&reason))],
    )
}

/// "on/total", the count of a chip and of a section's heading.
fn tally_text(ctx: &egui::Context, tally: Tally) -> String {
    i18n::text_with(
        ctx,
        "toggles-section-count",
        &[
            ("on", Arg::from(tally.on)),
            ("total", Arg::from(tally.total)),
        ],
    )
    .into_owned()
}

/// [`tally_text`], or "?/total" while a state it counts is unread, since
/// how many are on is not known then.
pub fn count_text(ctx: &egui::Context, tally: Tally, read: bool) -> String {
    if read {
        return tally_text(ctx, tally);
    }

    i18n::text_with(
        ctx,
        "toggles-section-count-unread",
        &[("total", Arg::from(tally.total))],
    )
    .into_owned()
}

/// [`count_text`], or none while nothing countable shows, since "0/0"
/// counts nothing.
pub fn shown_count(ctx: &egui::Context, tally: Tally, read: bool) -> Option<String> {
    (tally.total > 0).then(|| count_text(ctx, tally, read))
}

fn notices(ui: &mut Ui, context: &PageContext<'_>, unknown: usize) {
    if context.probed && unknown > 0 {
        let count = [("count", Arg::from(unknown))];
        let text = i18n::text_with(ui.ctx(), "toggles-unknown", &count);
        if read_again_banner(ui, Tone::Warning, &text, true) {
            context.commands.send(AppCommand::ReadSystem);
        }

        ui.add_space(ui.tokens().sizes.card_gap);
    } else {
        no_banner(ui);
    }
}

/// Whether the page says why. Not for a stale id or an unmet entry, whose
/// switch already rests.
pub const fn has_banner(refused: &ToggleRefusal) -> bool {
    match refused.refusal {
        Refusal::Account(_)
        | Refusal::Kernel(_)
        | Refusal::Protected(_)
        | Refusal::TakesAlong(_)
        | Refusal::Package(_) => true,
        Refusal::Unknown | Refusal::Unmet => false,
    }
}

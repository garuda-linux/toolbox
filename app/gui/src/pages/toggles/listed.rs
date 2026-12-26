//! What a toggle page lists of its catalog, built when the catalog's
//! state, the queue, the search or the look change and kept until then,
//! so a frame builds no text: the chips' texts, the sections that have a
//! match and their entries as rows.

use std::borrow::Cow;
use std::sync::Arc;

use egui::Ui;
use egui::text::LayoutJob;
use toolbox_catalog::SectionId;
use toolbox_core::features::search::Needle;
use toolbox_core::features::toggles::shown::{self, Control, Entry, Section, Tally};
use toolbox_gui_kit::fonts::{self, BODY, SMALL, Weight};
use toolbox_gui_kit::icons::{self, Icon};
use toolbox_gui_kit::row_cache::Same;
use toolbox_gui_kit::tokens;
use toolbox_gui_kit::widgets::{ListItem, Tone, highlighted};
use toolbox_plan::{EntryId, PackageName, WebUrl};

use super::control::Setting;
use super::{catalog_text, control, count_text, entry};
use crate::catalogs::CatalogId;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::actions::{
    CopyName, Named, OpenWebsite, RowKind, Section as Actions, Website,
};

#[derive(Debug, Default)]
pub struct Listed {
    pub(super) chips: Vec<SectionChip>,
    pub(super) unknown: usize,
    /// The sections with an entry the search matched.
    pub(super) sections: Vec<SectionRows>,
}

/// A catalog section's chip, as [`super::LeadChip`] is a lead section's.
#[derive(Debug)]
pub(super) struct SectionChip {
    pub id: SectionId,
    pub title: String,
    pub tally: Tally,
    /// Every entry it counts shows a state.
    pub read: bool,
    /// Such as "2/4" beside the title, "?/4" while a state is unread.
    pub count: String,
}

#[derive(Debug)]
pub(super) struct SectionRows {
    pub id: SectionId,
    pub title: String,
    /// Such as "2/8".
    pub count: String,
    pub entries: Vec<EntryRow>,
}

#[derive(Debug)]
pub struct EntryRow {
    pub id: EntryId,
    pub title: String,
    /// What screen readers say for the row: the title and its note.
    pub name: String,
    pub title_job: Arc<LayoutJob>,
    pub description: Arc<LayoutJob>,
    /// What the entry waits for, beside the title.
    pub note: Option<(Cow<'static, str>, Tone)>,
    /// A probe could not read what the entry checks.
    pub unknown: bool,
    pub control: Control,
    pub setting: Setting,
    /// "Installed" or "Enabled" beside the title of an entry that is.
    pub status: Option<Cow<'static, str>>,
    pub on: bool,
    pub changeable: bool,
    pub url: Option<WebUrl>,
    /// The catalog's glyph, shown in place of a picture.
    pub glyph: Option<Icon>,
    /// The picture's address for egui's loaders.
    pub picture: Option<String>,
    /// The package an entry without a picture of its own looks one up for.
    pub package: Option<PackageName>,
    /// What picks the hue of the letter tile shown without a picture.
    pub tile_package: String,
    pub menu: String,
}

pub struct EntryRows;

#[derive(Clone, Debug, Default)]
pub struct Steps(pub(super) Arc<Listed>);

impl RowKind for EntryRows {
    type Item = EntryRow;

    const SECTIONS: &'static [Actions<EntryRow>] = &[Actions {
        heading: None,
        actions: &[&OpenWebsite, &CopyName],
    }];
}

impl Listed {
    /// The page's catalog part for `sections`, the entries `query`
    /// (trimmed, lower case) matches.
    pub fn of(
        ui: &Ui,
        context: &PageContext<'_>,
        catalog: CatalogId,
        sections: &[Section<'_>],
        query: &Needle,
    ) -> Self {
        let ctx = ui.ctx();
        let chips = sections
            .iter()
            .map(|section| {
                let matched = |entry: &Entry<'_>| entry::matches(ctx, catalog, entry, query);
                let tally = section.tally(matched);
                let read = section.read(matched);
                SectionChip {
                    id: section.section.id().clone(),
                    title: section_title(ctx, catalog, section),
                    tally,
                    read,
                    count: count_text(ctx, tally, read),
                }
            })
            .collect();

        let unknown = shown::unknown(sections);
        let sections = sections
            .iter()
            .filter_map(|section| SectionRows::of(ui, context, catalog, section, query))
            .collect();

        Self {
            chips,
            unknown,
            sections,
        }
    }
}

impl SectionRows {
    fn of(
        ui: &Ui,
        context: &PageContext<'_>,
        catalog: CatalogId,
        section: &Section<'_>,
        query: &Needle,
    ) -> Option<Self> {
        let ctx = ui.ctx();
        let entries: Vec<EntryRow> = section
            .entries
            .iter()
            .filter(|entry| entry::matches(ctx, catalog, entry, query))
            .map(|entry| EntryRow::of(ui, context, catalog, entry, query))
            .collect();

        if entries.is_empty() {
            return None;
        }

        let matched = |entry: &Entry<'_>| entry::matches(ctx, catalog, entry, query);
        Some(Self {
            id: section.section.id().clone(),
            title: section_title(ctx, catalog, section),
            count: count_text(ctx, section.tally(matched), section.read(matched)),
            entries,
        })
    }
}

impl EntryRow {
    fn of(
        ui: &Ui,
        context: &PageContext<'_>,
        catalog: CatalogId,
        entry: &Entry<'_>,
        query: &Needle,
    ) -> Self {
        let ctx = ui.ctx();
        let tokens = tokens::current(ctx);
        let title = catalog_text(ctx, catalog, entry.entry.id().as_str(), entry.entry.title());
        let ink = if entry.changeable() {
            tokens.text
        } else {
            tokens.dim
        };

        let strong = fonts::font(ui.style(), Weight::SemiBold, BODY);
        let title_job = highlighted(ui, &title, query.as_str(), strong, ink);
        let small = fonts::font(ui.style(), Weight::Plain, SMALL);
        let words = entry::description(ctx, catalog, entry);
        let description = control::cut(highlighted(
            ui,
            &words,
            query.as_str(),
            small,
            tokens.secondary,
        ));

        let control = control::of(catalog, entry);

        let note = entry::note(ctx, catalog, entry, control);
        let status = entry::status(catalog, entry, control).map(|text| i18n::text(ctx, text));

        let name = note
            .as_ref()
            .map(|(note, _)| note)
            .or(status.as_ref())
            .map_or_else(|| title.clone(), |note| format!("{title}, {note}"));

        Self {
            id: entry.entry.id().clone(),
            name,
            title_job: Arc::new(title_job),
            description: Arc::new(description),
            note,
            unknown: context.probed && entry.unread(),
            control,
            setting: control::setting(catalog),
            status,
            on: entry.state.shown_on(),
            changeable: entry.changeable(),
            glyph: entry.entry.glyph().and_then(icons::named),
            picture: entry::picture_file(context, catalog, entry)
                .map(|file| icons::picture_uri(&file)),
            package: entry::checked_package(entry.entry).cloned(),
            tile_package: entry::tile_package(entry.entry).to_owned(),
            menu: i18n::text_with(ctx, "row-menu", &[("name", Arg::from(&title))]).into_owned(),
            url: entry.entry.url().cloned(),
            title,
        }
    }
}

impl ListItem for EntryRow {
    fn key(&self) -> &str {
        self.id.as_str()
    }

    fn name(&self) -> &str {
        &self.name
    }

    /// A switch flips by its whole row, a button only by itself.
    fn acts(&self) -> bool {
        self.setting == Setting::Switch
    }
}

impl Named for EntryRow {
    fn copied_name(&self) -> &str {
        &self.title
    }
}

impl Website for EntryRow {
    fn website(&self) -> Option<&WebUrl> {
        self.url.as_ref()
    }
}

impl Steps {
    pub fn identity(&self) -> Same<Listed> {
        Same::of(&self.0)
    }

    pub fn is_empty(&self) -> bool {
        self.0.chips.is_empty()
    }

    pub fn pairs(&self) -> impl Iterator<Item = (&SectionId, &str)> {
        self.0
            .chips
            .iter()
            .map(|chip| (&chip.id, chip.title.as_str()))
    }

    pub fn len(&self) -> usize {
        self.0.chips.len()
    }
}

fn section_title(ctx: &egui::Context, catalog: CatalogId, section: &Section<'_>) -> String {
    let section = section.section;
    catalog_text(ctx, catalog, section.id().as_str(), section.title())
}

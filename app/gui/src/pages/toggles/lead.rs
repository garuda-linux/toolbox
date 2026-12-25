//! Sections a toggle page shows before its catalog's, under the same
//! search and chips, as System Tweaks' system-wide choices.

use std::borrow::Cow;

use egui::{Context, Ui};
use toolbox_catalog::SectionId;
use toolbox_core::features::search::Needle;
use toolbox_core::features::toggles::shown::Tally;

use crate::pages::PageContext;

/// The chip picked, a lead section's or a catalog section's. The page
/// keeps the catalog's id owned, the chips borrow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick<S> {
    Lead(&'static str),
    Section(S),
}

impl Pick<SectionId> {
    pub const fn borrowed(&self) -> Pick<&SectionId> {
        match self {
            Self::Lead(id) => Pick::Lead(id),
            Self::Section(id) => Pick::Section(id),
        }
    }
}

impl Pick<&SectionId> {
    pub fn owned(self) -> Pick<SectionId> {
        match self {
            Self::Lead(id) => Pick::Lead(id),
            Self::Section(id) => Pick::Section(id.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeadChip {
    pub id: &'static str,
    pub title: Cow<'static, str>,
    /// What is on of the rows the search matched, for the chip and the
    /// All chip's sum.
    pub tally: Tally,
    /// Whether every state the tally counts was read.
    pub read: bool,
    /// Such as "2/4" or "?/4" beside the title, none while the search
    /// shows nothing to count.
    pub count: Option<String>,
}

impl LeadChip {
    pub fn new(
        ctx: &Context,
        id: &'static str,
        title: Cow<'static, str>,
        (tally, read): (Tally, bool),
    ) -> Self {
        Self {
            id,
            title,
            tally,
            read,
            count: super::shown_count(ctx, tally, read),
        }
    }

    /// Without a count, for a section whose rows are mostly pickers, which
    /// are never on or off.
    pub const fn uncounted(
        id: &'static str,
        title: Cow<'static, str>,
        tally: (Tally, bool),
    ) -> Self {
        let (tally, read) = tally;
        Self {
            id,
            title,
            tally,
            read,
            count: None,
        }
    }
}

pub trait LeadSections {
    /// What the sections show, read from the system and the queue alone,
    /// so the page keeps it until either changes.
    type Data: core::fmt::Debug;

    fn data(&self, context: &PageContext<'_>) -> Self::Data;

    /// Each section's chip, in the order they show, its count over the
    /// rows `query` matches.
    fn chips(&self, ctx: &Context, data: &Self::Data, query: &Needle) -> Vec<LeadChip>;

    /// How many of the rows could not be read, for the page's banner.
    fn unread(&self, _data: &Self::Data) -> usize {
        0
    }

    /// Shows section `id` with its rows that match `query`. Returns whether
    /// it showed a row.
    fn show(
        &self,
        ui: &mut Ui,
        on: (&PageContext<'_>, &Self::Data),
        id: &str,
        query: &Needle,
    ) -> bool;
}

#[derive(Clone, Copy, Debug)]
pub struct NoLead;

impl LeadSections for NoLead {
    type Data = ();

    fn data(&self, _context: &PageContext<'_>) {}

    fn chips(&self, _ctx: &Context, (): &(), _query: &Needle) -> Vec<LeadChip> {
        Vec::new()
    }

    fn show(&self, _ui: &mut Ui, _: (&PageContext<'_>, &()), _id: &str, _query: &Needle) -> bool {
        false
    }
}

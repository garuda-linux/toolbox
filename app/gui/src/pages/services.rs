//! The Services page: system or user units, live from systemd, with a
//! search, filters and an order. Start, stop and the journal run at once
//! in the Console, enabling and masking wait in the queue.

mod ask;
mod row;
#[cfg(test)]
mod tests;
mod texts;
mod unit_row;

use std::sync::Arc;

use egui::Ui;
use toolbox_core::features::services::{Counts, Filter, Shown, UnitOrder, counts, view};
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::{
    Chip, RowHeights, RowList, Tone, after_skeleton, banner, card, counted_chips, empty_state,
    hold_content, no_banner, page_toolbar, skeleton_rows,
};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_plan::{UnitScope, VariantArray as _};
use toolbox_state::services::UnitInfo;
use unit_row::UnitRow;

use super::header::{TabText, TabbedIds, search, tabbed_header_reading};
use super::rows::{Look, read_again_state, sort_select};
use super::search_empty::hidden_matches_state;
use super::{PageContext, PageView, plan_running};
use crate::command::{AppCommand, ServiceCommand};
use crate::i18n;
use crate::i18n::Arg;
use crate::page::PageId;
use crate::pages::Titled;
use crate::refused::Shown as _;
use crate::units::{Units, UnitsFailure, UnitsProblem};

/// Placeholder rows while the first list comes, enough to fill a window.
const SKELETON_ROWS: usize = 6;

#[derive(Debug)]
pub struct ServicesPage {
    scope: UnitScope,
    filter: Filter,
    order: UnitOrder,
    rows: RowCache<RowsKey, Listed>,
}

/// What the list shows for one filter, search and order.
#[derive(Debug)]
struct Listed {
    rows: Vec<UnitRow>,
    counts: Counts,
}

/// What the rows come from besides the search: the picked chip, the
/// order, the scope, the list, the queue and the look.
type RowsKey = (Shown, UnitOrder, UnitScope, Same<Vec<UnitInfo>>, u64, Look);

impl TabText for UnitScope {
    fn text_id(self) -> &'static str {
        match self {
            Self::System => "services-system",
            Self::User => "services-user",
        }
    }
}

impl Default for ServicesPage {
    fn default() -> Self {
        Self {
            scope: UnitScope::System,
            filter: Filter::default(),
            order: UnitOrder::Name,
            rows: RowCache::default(),
        }
    }
}

impl PageView for ServicesPage {
    fn left(&mut self, ctx: &egui::Context) {
        ask::forget(ctx);
    }

    fn place(&self) -> u64 {
        super::place_of(&self.scope)
    }

    fn header(&mut self, ui: &mut Ui, context: &PageContext<'_>) -> bool {
        self.title(ui, context);
        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let _ui = tracing::trace_span!("services ui").entered();
        ask::show(ui.ctx(), context.commands);
        plan_running(ui, context);

        refused(ui, context);

        let ctx = ui.ctx().clone();
        let height = row::height(ui);
        let listed = context.service::<Units>().get(self.scope);
        let first_load = ui.make_persistent_id(("services-content", self.scope));
        let Some(units) = listed.latest() else {
            self.filters(ui, None);
            ui.add_space(ui.tokens().sizes.header_gap);
            if let Some(failure) = listed.error() {
                let said = i18n::text(&ctx, failure_text(*failure, self.scope));
                if read_again_state(ui, icons::ERROR, &said, "") {
                    context.commands.send(ServiceCommand::Refresh(self.scope));
                }
            } else {
                let name = i18n::text(&ctx, "services-reading");
                hold_content(&ctx, first_load);
                card(ui, |ui| skeleton_rows(ui, SKELETON_ROWS, height, &name));
            }

            return;
        };

        let built = self.built(ui, context, units);
        self.filters(ui, Some(built.counts));
        ui.add_space(ui.tokens().sizes.header_gap);
        if let Some(failure) = listed.error() {
            let again = i18n::text(&ctx, "common-read-again");
            let said = i18n::text(&ctx, failure_text(*failure, self.scope));
            if banner(ui, Tone::Error, &said, &[&again]).value == Some(0) {
                context.commands.send(ServiceCommand::Refresh(self.scope));
            }

            ui.add_space(ui.tokens().sizes.header_gap);
        } else {
            no_banner(ui);
        }

        after_skeleton(ui, first_load, |ui| self.list(ui, context, &built, height));
    }
}

impl ServicesPage {
    pub const fn show_scope(&mut self, scope: UnitScope) {
        self.scope = scope;
    }

    /// Lists every failed unit of the system, whatever was searched before.
    pub fn show_failed(&mut self) {
        self.scope = UnitScope::System;
        self.filter = Filter {
            search: String::new(),
            shown: Shown::Failed,
        };
    }

    /// Lists every unit of the system `text` finds.
    pub fn search_for(&mut self, text: &str) {
        self.scope = UnitScope::System;
        self.filter = Filter {
            search: text.to_owned(),
            shown: Shown::All,
        };
    }

    /// The rows the filter lets through and the chips' counts, from the
    /// cache while nothing they come from changed.
    fn built(
        &mut self,
        ui: &Ui,
        context: &PageContext<'_>,
        units: &Arc<Vec<UnitInfo>>,
    ) -> Arc<Listed> {
        let rest = (
            self.filter.shown,
            self.order,
            self.scope,
            Same::of(units),
            context.revision,
            Look::of(ui),
        );

        self.rows.get(&[&self.filter.search], rest, || {
            let _build = tracing::trace_span!("build rows").entered();
            let query = self.filter.search.trim();
            let rows = view::rows(units, &self.filter, self.order, self.scope, context.changes)
                .iter()
                .map(|row| UnitRow::of(ui, row, self.scope, query))
                .collect();

            Listed {
                rows,
                counts: counts(units, &self.filter.search),
            }
        })
    }

    fn list(&mut self, ui: &mut Ui, context: &PageContext<'_>, built: &Listed, height: f32) {
        let ctx = ui.ctx().clone();
        if built.rows.is_empty() {
            self.nothing_listed(ui, built.counts);
            return;
        }

        let list = i18n::text(&ctx, "page-services");
        let _rows = tracing::trace_span!("rows").entered();
        row::column_caption(ui, self.scope);
        ui.add_space(ui.tokens().sizes.tight_gap);
        ui.enabled_ui(!context.busy, |ui| {
            RowList::new(("units", self.scope), &list, RowHeights::Fixed(height)).show(
                ui,
                built.rows.as_slice(),
                |ui, row, state| row::show(ui, context, row, state),
            );
        });
    }

    /// The search finds units the picked chip hides: one click shows
    /// them, the search stays.
    fn nothing_listed(&mut self, ui: &mut Ui, counts: Counts) {
        let ctx = ui.ctx().clone();
        if self.filter.shown == Shown::All || counts.all == 0 {
            empty_state(
                ui,
                icons::SYSTEM_SEARCH,
                &i18n::text(&ctx, "services-none"),
                &i18n::text(&ctx, "services-none-detail"),
            );
            return;
        }

        let chip = i18n::text(&ctx, texts::show_id(self.filter.shown));
        let filter = [("filter", Arg::from(&*chip))];
        let title = i18n::text_with(&ctx, "services-nothing-in-filter", &filter);
        let detail = i18n::text(&ctx, "services-nothing-in-filter-detail");
        if hidden_matches_state(
            ui,
            Titled {
                title: &title,
                detail: &detail,
            },
            counts.all,
        ) {
            self.filter.shown = Shown::All;
        }
    }

    fn title(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let ids = TabbedIds {
            title: "page-services",
            subtitle: "page-services-subtitle",
            tabs: "services-scope",
        };

        let scopes = [UnitScope::System, UnitScope::User];
        let reading = context.service::<Units>().get(self.scope).is_loading();
        let done = tabbed_header_reading(ui, ids, &scopes, self.scope, reading, |ui| {
            // The sort shows off until a list exists. The search is on while
            // one is read, so what is typed right after the page opens is kept.
            let listed = context
                .service::<Units>()
                .get(self.scope)
                .latest()
                .is_some();

            page_toolbar(
                ui,
                self,
                |page, ui| {
                    ui.enabled_ui(listed || reading, |ui| {
                        let field = &mut page.filter.search;
                        _ = search(ui, field, "services-search", "services-search");
                    });
                },
                |page, ui| {
                    ui.enabled_ui(listed, |ui| page.sort(ui));
                },
            );
        });

        if let Some(picked) = done.picked {
            self.scope = picked;
        }

        if done.refresh {
            context.commands.send(ServiceCommand::Refresh(self.scope));
        }
    }

    fn sort(&mut self, ui: &mut Ui) {
        let orders = [
            (UnitOrder::Name, "services-sort-name"),
            (UnitOrder::State, "services-sort-state"),
        ];

        sort_select(ui, "services-sort", &orders, &mut self.order);
    }

    /// The chips, off and counting nothing before the first list.
    fn filters(&mut self, ui: &mut Ui, counts: Option<Counts>) {
        let ctx = ui.ctx().clone();
        let labels: Vec<_> = Shown::VARIANTS
            .iter()
            .map(|&shown| {
                let label = i18n::text(&ctx, texts::show_id(shown));
                let count = counts.map(|counts| counts.of(shown).to_string());
                (shown, label, count)
            })
            .collect();

        let options: Vec<Chip<'_, Shown>> = labels
            .iter()
            .map(|(shown, label, count)| Chip {
                id: *shown,
                title: label,
                count: count.as_deref(),
            })
            .collect();

        let current = self.filter.shown;
        let picked = ui
            .enabled_ui(counts.is_some(), |ui| {
                counted_chips(ui, "services-shown", &options, current).value
            })
            .inner;

        if let Some(picked) = picked {
            self.filter.shown = picked;
        }
    }
}

/// A start, stop or journal that did not run, as another plan ran, or a
/// wish the page's rule refused, until dismissed.
fn refused(ui: &mut Ui, context: &PageContext<'_>) {
    let Some(problem) = context.service::<Units>().problem() else {
        no_banner(ui);
        return;
    };

    let ctx = ui.ctx().clone();
    let text = match problem {
        UnitsProblem::Busy => i18n::text(&ctx, "common-busy-not-run"),
        UnitsProblem::Refused(refusal) => i18n::text(&ctx, refusal.text_id()),
        UnitsProblem::Package(refused) => refused.text(&ctx),
        UnitsProblem::NotListed(unit) => i18n::text_with(
            &ctx,
            "services-not-listed",
            &[("name", Arg::from(unit.as_str()))],
        ),
    };

    let dismiss = i18n::text(&ctx, "common-dismiss");
    if banner(ui, Tone::Warning, &text, &[&dismiss]).value == Some(0) {
        context
            .commands
            .send(AppCommand::DismissRefusal(PageId::Services));
    }

    ui.add_space(ui.tokens().sizes.header_gap);
}

/// The user's own manager can fail while the system's answers, so each
/// tab names its own.
const fn failure_text(failure: UnitsFailure, scope: UnitScope) -> &'static str {
    match (scope, failure) {
        (UnitScope::System, UnitsFailure::Unavailable) => "services-unavailable",
        (UnitScope::System, UnitsFailure::Denied) => "services-denied",
        (UnitScope::System, UnitsFailure::Failed) => "services-failed",
        (UnitScope::User, UnitsFailure::Unavailable) => "services-user-unavailable",
        (UnitScope::User, UnitsFailure::Denied) => "services-user-denied",
        (UnitScope::User, UnitsFailure::Failed) => "services-user-failed",
    }
}

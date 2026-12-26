//! Files of the user are edited here too, and their menu opens them in
//! the desktop's app.
//!
//! Root-owned files are edited as a private copy in the Console and
//! written back by the helper after the user saw what changed. A few are
//! only shown.

mod list;
pub(super) mod review;
#[cfg(test)]
mod tests;
mod texts;
mod view;

use std::collections::BTreeSet;

use egui::Ui;
pub use list::entry_name;
use toolbox_core::features::configs::session::Session;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{
    ButtonKind, PillButton, Tone, banner, mono_small, no_banner, page_toolbar,
};
use toolbox_plan::EntryId;

use super::header::{refresh_header_reading, search};
use super::rows::refused_page_banner;
use super::{PageContext, PageView};
use crate::command::ConfigsCommand;
use crate::configs::Configs;
use crate::i18n;
use crate::page::PageId;
use crate::pages::Titled;

#[derive(Debug, Default)]
pub struct ConfigsPage {
    search: String,
    expanded: BTreeSet<EntryId>,
    rows: list::Rows,
    measured: review::Measured,
    /// The review dialog was closed, the changes still wait.
    review_closed: bool,
}

impl PageView for ConfigsPage {
    fn left(&mut self, ctx: &egui::Context) {
        review::forget(ctx);
    }

    fn header(&mut self, ui: &mut Ui, context: &PageContext<'_>) -> bool {
        let reading = context.service::<Configs>().reading();
        if refresh_header_reading(
            ui,
            Titled {
                title: "page-configs",
                detail: "page-configs-subtitle",
            },
            reading,
            |ui| {
                page_toolbar(
                    ui,
                    &mut self.search,
                    |text, ui| _ = search(ui, text, "configs-search", "configs-search"),
                    |_, _| {},
                );
            },
        ) {
            context.commands.send(ConfigsCommand::Refresh);
        }

        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let _ui = tracing::trace_span!("configs ui").entered();
        let refused = context.service::<Configs>().refusal();
        refused_page_banner(ui, context, refused, Tone::Error, PageId::Configs);
        self.status(ui, context);
        list::show(
            ui,
            context,
            &mut self.search,
            &mut self.expanded,
            &mut self.rows,
        );

        let ctx = ui.ctx().clone();
        let configs = context.service::<Configs>();
        let session = configs.session();
        if let Session::Review(edited, problem) = session {
            if !self.review_closed {
                self.review_closed =
                    review::show(&ctx, context, edited, problem.as_ref(), &mut self.measured);
            }
        } else {
            self.review_closed = false;
        }

        view::show(&ctx, context, configs.viewing().view());
    }
}

impl ConfigsPage {
    pub fn search_for(&mut self, text: &str) {
        text.clone_into(&mut self.search);
    }

    fn status(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let session = context.service::<Configs>().session();
        let Some(text) = texts::status(ui.ctx(), session) else {
            no_banner(ui);
            return;
        };

        // One automatic id whatever shows, as `no_banner` takes.
        ui.scope(|ui| self.status_line(ui, context, &text));
    }

    fn status_line(&mut self, ui: &mut Ui, context: &PageContext<'_>, text: &str) {
        let ctx = ui.ctx().clone();
        let session = context.service::<Configs>().session();
        let (tone, finished) = match session {
            Session::Failed(_, _) => (Tone::Error, true),
            Session::Saved { path: _, backup: _ } => (Tone::Success, true),
            Session::Unchanged(_) => (Tone::Neutral, true),
            Session::Idle
            | Session::Reading(_)
            | Session::Editing(_, _)
            | Session::Comparing(_, _)
            | Session::Rereading(_)
            | Session::Review(_, _)
            | Session::Writing(_, _) => (Tone::Neutral, false),
        };

        let dismiss = i18n::text(&ctx, "common-dismiss");
        let action = finished.then_some(dismiss.as_ref());
        if banner(ui, tone, text, action.as_slice()).value == Some(0) {
            context.commands.send(ConfigsCommand::Dismiss);
        }

        if let Session::Failed(_, problem) = session
            && let Some(detail) = texts::detail(problem)
        {
            ui.label(mono_small(ui, &detail, ui.tokens().text));
        }

        let word = |id: &str| i18n::text(&ctx, id);
        ui.horizontal(|ui| match session {
            Session::Editing(_, _) => {
                if PillButton::new(&word("common-show-console"), ButtonKind::Soft)
                    .show(ui)
                    .clicked()
                {
                    context.commands.send(ConfigsCommand::ShowConsole);
                }

                if PillButton::new(&word("configs-cancel-edit"), ButtonKind::Soft)
                    .show(ui)
                    .clicked()
                {
                    context.commands.send(ConfigsCommand::Discard);
                }
            }
            Session::Review(_, _) if self.review_closed => {
                if PillButton::new(&word("configs-review"), ButtonKind::Soft)
                    .show(ui)
                    .clicked()
                {
                    self.review_closed = false;
                }
            }
            Session::Idle
            | Session::Reading(_)
            | Session::Comparing(_, _)
            | Session::Rereading(_)
            | Session::Review(_, _)
            | Session::Writing(_, _)
            | Session::Saved { path: _, backup: _ }
            | Session::Unchanged(_)
            | Session::Failed(_, _) => {}
        });

        ui.add_space(ui.tokens().sizes.card_gap);
    }
}

//! The Maintenance page: package care and tools, the settings reset and
//! the repairs, one tab each.
//!
//! What runs goes to the Console, so every button that starts a plan
//! waits while one runs. The tools open in their own windows.

mod common;
pub mod palette;
mod repairs;
mod reset;
#[cfg(test)]
mod tests;

use std::borrow::Cow;

use egui::Ui;
use strum::VariantArray as _;
use toolbox_gui_kit::icons::Icon;
use toolbox_gui_kit::widgets::{
    ActionRow, SkeletonRows, Tone, card, no_banner, push_height, row_height, skeleton_list,
    text_block_height_with,
};
use toolbox_system::mirrors::{RankError, StartError};

use super::header::{TabText, TabbedIds, tabbed_header_reading};
use super::merges::{self, MergeDialog};
use super::rows::{read_again_banner, refusal_banner};
use super::{PageContext, PageView, plan_running};
use crate::command::{HomeCommand, MaintenanceCommand};
use crate::i18n;
use crate::i18n::Arg;
use crate::maintenance::{Maintenance, MaintenanceProblem};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, strum::VariantArray)]
pub enum Tab {
    #[default]
    Common,
    Reset,
    Repairs,
}

#[derive(Debug, Default)]
pub struct MaintenancePage {
    tab: Tab,
    asking: Option<repairs::Asked>,
    merges: Option<MergeDialog>,
}

impl Tab {
    pub const fn text_id(self) -> &'static str {
        match self {
            Self::Common => "maintenance-tab-common",
            Self::Reset => "maintenance-tab-reset",
            Self::Repairs => "maintenance-tab-repairs",
        }
    }
}

impl TabText for Tab {
    fn text_id(self) -> &'static str {
        Self::text_id(self)
    }
}

impl MaintenancePage {
    /// Opens `tab`, for the palette and the self-test. An open question
    /// belongs to the tab it was asked on, so it closes unanswered.
    pub const fn show_tab(&mut self, tab: Tab) {
        self.close_questions();
        self.tab = tab;
    }

    pub(super) fn undecided_merges(&self) -> impl Iterator<Item = &str> {
        self.merges.iter().flat_map(MergeDialog::undecided)
    }

    const fn close_questions(&mut self) {
        self.asking = None;
    }
}

impl PageView for MaintenancePage {
    fn place(&self) -> u64 {
        super::place_of(&self.tab)
    }

    fn left(&mut self, _ctx: &egui::Context) {
        self.close_questions();
    }

    fn header(&mut self, ui: &mut Ui, context: &PageContext<'_>) -> bool {
        let ids = TabbedIds {
            title: "page-maintenance",
            subtitle: "page-maintenance-subtitle",
            tabs: "maintenance-tabs",
        };

        let reading = context.home.programs.is_none() && !context.home.programs_failed;
        let done = tabbed_header_reading(ui, ids, Tab::VARIANTS, (self.tab, reading), |_| {});
        if let Some(picked) = done.picked.filter(|picked| *picked != self.tab) {
            self.show_tab(picked);
        }

        if done.refresh {
            context.commands.send(MaintenanceCommand::Refresh);
        }

        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let _ui = tracing::trace_span!("maintenance ui").entered();
        if self.tab != Tab::Reset {
            plan_running(ui, context);
        }

        problem(ui, context);
        match self.tab {
            Tab::Common => common::show(ui, context, (&mut self.asking, &mut self.merges)),
            Tab::Reset => reset::show(ui, context),
            Tab::Repairs => repairs::show(ui, context, &mut self.asking),
        }

        if let Some(dialog) = self.merges.as_mut()
            && merges::show(dialog, ui.ctx(), context)
        {
            self.merges = None;

            context.commands.send(HomeCommand::CloseMerges);
        }
    }
}

/// Why the last tool did not start or the mirrors were not ranked, until
/// dismissed.
fn problem(ui: &mut Ui, context: &PageContext<'_>) {
    let Some(problem) = context.service::<Maintenance>().problem() else {
        no_banner(ui);
        return;
    };

    let ctx = ui.ctx().clone();
    let text = match problem {
        MaintenanceProblem::Absent { tool, program } => {
            let name = i18n::text(&ctx, tool.text_id());
            i18n::text_with(
                &ctx,
                "maintenance-problem-launch-absent",
                &[("tool", Arg::from(&name)), ("program", Arg::from(program))],
            )
        }
        MaintenanceProblem::Mirrors(problem) => {
            let id = match problem {
                RankError::TimedOut => "maintenance-problem-mirrors-timeout",
                RankError::NotStarted(_) => "maintenance-problem-mirrors-start",
                RankError::Failed(_) | RankError::TooLarge | RankError::Cancelled => {
                    "maintenance-problem-mirrors-exit"
                }

                RankError::Unreadable(_) | RankError::Invalid(_) => {
                    "maintenance-problem-mirrors-invalid"
                }
            };

            let reason = match problem {
                RankError::NotStarted(start) => start_words(&ctx, start),
                RankError::TimedOut
                | RankError::Cancelled
                | RankError::Failed(_)
                | RankError::TooLarge
                | RankError::Unreadable(_)
                | RankError::Invalid(_) => Cow::default(),
            };

            i18n::text_with(&ctx, id, &[("reason", Arg::from(&reason))])
        }
        MaintenanceProblem::Busy => i18n::text(&ctx, "common-busy-not-started"),
    };

    if refusal_banner(ui, Tone::Error, &text) {
        context.commands.send(MaintenanceCommand::DismissProblem);
    }
}

/// The reason a ranking did not start, in words. Only the system's own
/// words are not translated.
fn start_words(ctx: &egui::Context, start: &StartError) -> Cow<'static, str> {
    match start {
        StartError::Missing => i18n::text(ctx, "maintenance-problem-mirrors-missing"),
        StartError::Failed(error) => Cow::Owned(error.to_string()),
        StartError::Panicked => i18n::text(ctx, "maintenance-problem-mirrors-panicked"),
    }
}

fn row(ui: &mut Ui, icon: Icon, id: &str, detail: &str, actions: impl FnOnce(&mut Ui)) {
    let title = i18n::text(ui.ctx(), id);
    ActionRow::new(icon, &title)
        .detail(detail)
        .show(ui, actions);
}

/// What stands in for a card whose programs are not known: `count`
/// placeholder rows named by the section's title `id`, or the notice that
/// the look for them failed.
fn waiting(ui: &mut Ui, context: &PageContext<'_>, id: &str, count: usize) {
    if context.home.programs_failed {
        let text = i18n::text(ui.ctx(), "maintenance-programs-failed");
        if read_again_banner(ui, Tone::Warning, &text, true) {
            context.commands.send(MaintenanceCommand::Refresh);
        }

        return;
    }

    let name = i18n::text(ui.ctx(), id);
    let rows = SkeletonRows {
        count,
        row_height: row_height(ui, text_block_height_with(ui, 2, push_height(ui))),
        leading: true,
    };

    card(ui, |ui| skeleton_list(ui, rows, &name));
}

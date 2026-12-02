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

use egui::Ui;
use toolbox_core::features::maintenance::page::LaunchCause;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::icons::Icon;
use toolbox_gui_kit::widgets::{
    ActionRow, ButtonKind, SkeletonRows, Tone, card, pill_button_at_least, push_height, row_height,
    section_intro, skeleton_list, text_block_height_with,
};
use toolbox_system::mirrors::{RankProblem, StartProblem};

use super::header::{TabText, TabbedIds, tabbed_header_reading};
use super::merges::{self, MergeDialog};
use super::rows::refusal_banner;
use super::{PageContext, PageView, plan_running};
use crate::command::{HomeCommand, MaintenanceCommand};
use crate::i18n;
use crate::i18n::Arg;
use crate::maintenance::{Maintenance, MaintenanceProblem};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Common,
    Reset,
    Repairs,
}

#[derive(Debug, Default)]
pub struct MaintenancePage {
    tab: Tab,
    confirming: bool,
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

    const fn close_questions(&mut self) {
        self.confirming = false;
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
            refresh: "maintenance-refresh",
        };

        let tabs = [Tab::Common, Tab::Reset, Tab::Repairs];
        let reading = context.home.programs.is_none() && !context.home.programs_failed;
        let done = tabbed_header_reading(ui, ids, &tabs, self.tab, reading);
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
            Tab::Reset => reset::show(ui, context, &mut self.confirming),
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
        return;
    };

    let ctx = ui.ctx().clone();
    let text = match problem {
        MaintenanceProblem::Launch {
            tool,
            cause,
            reason,
        } => {
            let id = match cause {
                LaunchCause::AbsentAfterInstall => "maintenance-problem-launch-absent",
            };

            let name = i18n::text(&ctx, tool.text_id());
            i18n::text_with(
                &ctx,
                id,
                &[("tool", Arg::from(&name)), ("reason", Arg::from(reason))],
            )
        }
        MaintenanceProblem::Mirrors(problem) => {
            let id = match problem {
                RankProblem::TimedOut => "maintenance-problem-mirrors-timeout",
                RankProblem::NotStarted(_) => "maintenance-problem-mirrors-start",
                RankProblem::Failed(_) | RankProblem::TooLarge | RankProblem::Cancelled => {
                    "maintenance-problem-mirrors-exit"
                }

                RankProblem::Unreadable(_) | RankProblem::Invalid(_) => {
                    "maintenance-problem-mirrors-invalid"
                }
            };

            let reason = match problem {
                RankProblem::NotStarted(start) => start_words(&ctx, start),
                RankProblem::TimedOut
                | RankProblem::Cancelled
                | RankProblem::Failed(_)
                | RankProblem::TooLarge
                | RankProblem::Unreadable(_)
                | RankProblem::Invalid(_) => String::new(),
            };

            i18n::text_with(&ctx, id, &[("reason", Arg::from(&reason))])
        }
        MaintenanceProblem::Busy => i18n::text(&ctx, "maintenance-problem-busy"),
    };

    if refusal_banner(ui, Tone::Error, &text, "maintenance-problem-dismiss") {
        context.commands.send(MaintenanceCommand::DismissProblem);
    }
}

/// The reason a ranking did not start, in words. Only the system's own
/// words are not translated.
fn start_words(ctx: &egui::Context, start: &StartProblem) -> String {
    match start {
        StartProblem::Missing => {
            i18n::text(ctx, "maintenance-problem-mirrors-missing").into_owned()
        }
        StartProblem::Failed(error) => error.to_string(),
        StartProblem::Panicked => {
            i18n::text(ctx, "maintenance-problem-mirrors-panicked").into_owned()
        }
    }
}

fn heading(ui: &mut Ui, id: &str) {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, id);
    let detail = i18n::text(&ctx, &format!("{id}-detail"));
    section_intro(ui, &title, &detail);
}

fn row(ui: &mut Ui, icon: Icon, id: &str, detail: &str, actions: impl FnOnce(&mut Ui)) {
    let title = i18n::text(ui.ctx(), id);
    ActionRow::new(icon, &title)
        .detail(detail)
        .show(ui, actions);
}

/// `count` placeholder rows of a card whose programs are still looked
/// for, named by the section's title `id`.
fn waiting(ui: &mut Ui, id: &str, count: usize) {
    let name = i18n::text(ui.ctx(), id);
    let rows = SkeletonRows {
        count,
        row_height: row_height(ui, text_block_height_with(ui, 2, push_height(ui))),
        leading: true,
    };

    card(ui, |ui| skeleton_list(ui, rows, &name));
}

/// A plan button at least `width` wide, for a column of buttons that share one width.
fn plan_button_at_least(
    ui: &mut Ui,
    context: &PageContext<'_>,
    id: &str,
    kind: ButtonKind,
    width: f32,
) -> bool {
    let text = i18n::text(ui.ctx(), id);
    ui.enabled_ui(!context.busy, |ui| {
        pill_button_at_least(ui, &text, kind, width)
    })
    .inner
    .clicked()
}

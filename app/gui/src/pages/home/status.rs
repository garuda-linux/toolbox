//! What needs attention: a row per thing to act on, or the checks that
//! passed.

mod checks;
mod rows;

use core::convert::Infallible;

use egui::{Label, Ui};
use jiff::Timestamp;
use toolbox_core::features::maintenance::RunNow;
use toolbox_gui_kit::fonts::{SECTION, SMALL, Weight};
use toolbox_gui_kit::icons::Icon;
use toolbox_gui_kit::widgets::{
    ActionRow, ButtonKind, Place, Tone, banner, card, card_row, icon_button_width,
    loading_indicator, refresh_button_busy, rich, run_now_button, split_row,
};
use toolbox_gui_kit::{Loadable, UiExt as _, tokens};
use toolbox_services::home::{Check, Overview, Reboot, Row};
use toolbox_system::{CallError, Host, Status};

use super::{HomePage, HomeProblem};
use crate::command::HomeCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::read_again_banner;
use crate::reader::ReadError;

pub fn show(
    page: &mut HomePage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    host: Option<&Host>,
    overview: Option<&Overview<'_>>,
) {
    let Some(reading) = context.home.status else {
        return;
    };

    ui.add_space(ui.tokens().sizes.block_gap);
    heading(ui, context, reading);
    ui.add_space(ui.tokens().sizes.card_gap);
    restart_problem(ui, context);

    let Some(overview) = overview else {
        if reading.error().is_some() && !reading.is_loading() {
            let text = i18n::text(ui.ctx(), "home-status-failed");
            if read_again_banner(ui, Tone::Warning, &text, true) {
                context.commands.send(HomeCommand::Refresh);
            }
        } else {
            ui.loading(&i18n::text(ui.ctx(), "home-checking"));
        }

        return;
    };

    failures(page, ui, context, overview);

    let reboot = Reboot::of(host);
    if !overview.attention(reboot) {
        if overview.failed.is_empty() {
            checks::all_clear(ui, overview);
        }

        return;
    }

    card(ui, |ui| {
        let _rows = tracing::trace_span!("rows").entered();
        for (index, row) in overview.rows(reboot).into_iter().enumerate() {
            card_row(ui, Place::at(index), |ui| match row {
                Row::Updates => rows::updates(page, ui, context, overview),
                Row::Aur => rows::aur(page, ui, context, overview),
                Row::Stale => rows::stale(ui, context),
                Row::Merges => rows::merges(page, ui, context, overview),
                Row::Disk => rows::disk(ui, context),
                Row::Services => rows::services(ui, context, overview),
                Row::Cleanup => rows::cleanup(ui, context, overview),
                Row::Health(level) => rows::health(ui, context, overview, level),
                Row::Restart => rows::restart(page, ui, context),
            });
        }
    });
}

/// The status with the facts' checks, once they are read.
pub(super) fn overview<'read>(
    status: &'read Status,
    context: &PageContext<'read>,
) -> Overview<'read> {
    let overview = Overview::of(status, Timestamp::now());

    match context.home.facts.and_then(Loadable::get) {
        Some(facts) => overview.with_facts(facts),
        None => overview,
    }
}

/// How many rows the status shows, for the greeting's summary.
pub(super) fn attention_rows(overview: &Overview<'_>, reboot: Reboot) -> usize {
    overview.rows(reboot).len()
}

fn heading(
    ui: &mut Ui,
    context: &PageContext<'_>,
    reading: &Loadable<Status, ReadError<Infallible>>,
) {
    let ctx = ui.ctx().clone();
    let tokens = tokens::current(&ctx);
    split_row(
        ui,
        icon_button_width(),
        |ui| {
            ui.horizontal(|ui| {
                let title = i18n::text(&ctx, "home-status");
                ui.label(rich(ui, &title, Weight::Bold, SECTION, tokens.text));
                if reading.is_loading() && reading.get().is_some() {
                    loading_indicator(ui, &i18n::text(&ctx, "home-checking"));
                }
            });
        },
        |ui| {
            let name = i18n::text(&ctx, "home-refresh");
            let busy = reading
                .is_loading()
                .then(|| i18n::text(&ctx, "common-reading"));

            if refresh_button_busy(ui, &name, busy.as_deref())
                .value
                .is_some()
            {
                context.commands.send(HomeCommand::Refresh);
            }
        },
    );
}

fn restart_problem(ui: &mut Ui, context: &PageContext<'_>) {
    let Some(HomeProblem::Restart(error)) = context.home.problem else {
        return;
    };

    let id = match error {
        CallError::Denied => "home-restart-denied",
        CallError::Unavailable
        | CallError::TimedOut { after: _ }
        | CallError::Failed {
            name: _,
            description: _,
        }
        | CallError::Bus { error: _ }
        | CallError::Unexpected { error: _ } => "home-restart-failed",
    };

    banner(ui, Tone::Error, &i18n::text(ui.ctx(), id), &[]);
    ui.add_space(ui.tokens().sizes.card_gap);
}

/// The reasons are a program's words, so they wait behind a button.
/// The ids are literals, so grep and the catalog checks see each one.
const fn failed_id(check: Check) -> &'static str {
    match check {
        Check::Updates => "home-failed-updates",
        Check::Aur => "home-failed-aur",
        Check::Merges => "home-failed-merges",
        Check::LastUpdate => "home-failed-last-update",
        Check::Disk => "home-failed-disk",
        Check::Services => "home-failed-services",
        Check::Cleanup => "home-failed-cleanup",
        Check::Health => "home-failed-health",
    }
}

fn failures(page: &mut HomePage, ui: &mut Ui, context: &PageContext<'_>, overview: &Overview<'_>) {
    if overview.failed.is_empty() {
        return;
    }

    let ctx = ui.ctx().clone();
    let count = overview.failed.len();
    let text = i18n::text_with(&ctx, "home-failed", &[("count", Arg::from(count))]);
    let action = i18n::text(
        &ctx,
        if page.details {
            "home-hide-details"
        } else {
            "home-show-details"
        },
    );

    let again = i18n::text(&ctx, "common-read-again");
    match banner(ui, Tone::Warning, &text, &[&action, &again]).value {
        Some(0) => page.details ^= true,
        Some(_) => context.commands.send(HomeCommand::Refresh),
        None => {}
    }

    if page.details {
        let tokens = tokens::current(&ctx);
        for (check, reason) in &overview.failed {
            let line = i18n::text_with(&ctx, failed_id(*check), &[("reason", Arg::from(reason))]);
            ui.add(Label::new(rich(ui, &line, Weight::Regular, SMALL, tokens.secondary)).wrap());
        }
    }

    ui.add_space(ui.tokens().sizes.card_gap);
}

/// A button that runs a plan at once. It waits while one runs.
fn run_button(ui: &mut Ui, context: &PageContext<'_>, id: &str, run: RunNow, kind: ButtonKind) {
    let text = i18n::text(ui.ctx(), id);
    let pressed = ui
        .enabled_ui(!context.busy, |ui| run_now_button(ui, &text, kind))
        .inner;

    if pressed.clicked() {
        context.commands.send(HomeCommand::RunNow(run));
    }
}

/// A row whose one Soft button runs a plan at once. `ids` are the title,
/// the detail and the button.
pub(super) fn run_row(
    ui: &mut Ui,
    context: &PageContext<'_>,
    icon: Icon,
    [title, detail, button]: [&str; 3],
    run: RunNow,
) {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, title);
    let detail = i18n::text(&ctx, detail);
    ActionRow::new(icon, &title).detail(&detail).show(ui, |ui| {
        run_button(ui, context, button, run, ButtonKind::Soft);
    });
}

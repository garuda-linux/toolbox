//! The reports on offer, a row each in the shape of Maintenance's rows:
//! the report's name and what it holds, and Collect. The row of the
//! report that runs offers Cancel instead.
//!
//! Seven rows leave the report too little room in a default window, so
//! they fold while one shows.

use egui::Ui;
use strum::VariantArray as _;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::icons::{self, Icon};
use toolbox_gui_kit::widgets::{
    ActionRow, ButtonKind, PillButton, Place, card, card_row, disclosure, section_intro,
};
use toolbox_services::diagnostics::page::State;
use toolbox_state::diagnostics::{Collector, Selection};

use crate::command::DiagnosticsCommand;
use crate::diagnostics::Diagnostics;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;

/// While a report shows, the rows fold behind `open`, so the report keeps
/// the room of the window.
pub fn show(ui: &mut Ui, context: &PageContext<'_>, open: &mut bool) {
    let ctx = ui.ctx().clone();
    let page = context.service::<Diagnostics>().page();
    if page.state == State::Report && !page.report.is_empty() {
        let another = i18n::text(&ctx, "diagnostics-another");
        if disclosure(ui, &another, *open).clicked() {
            *open ^= true;
        }

        if !*open {
            return;
        }

        ui.add_space(ui.tokens().sizes.control_gap);
    } else {
        let title = i18n::text(&ctx, "diagnostics-reports");
        let intro = i18n::text(&ctx, "diagnostics-idle-detail");
        section_intro(ui, &title, &intro);
    }

    card(ui, |ui| {
        // The full report holds all the others, so it leads.
        let choices = core::iter::once(Selection::All)
            .chain(Collector::VARIANTS.iter().copied().map(Selection::One));

        for (index, choice) in choices.enumerate() {
            card_row(ui, Place::at(index), |ui| row(ui, context, choice));
        }
    });
}

fn row(ui: &mut Ui, context: &PageContext<'_>, choice: Selection) {
    let ctx = ui.ctx().clone();
    let page = context.service::<Diagnostics>().page();
    let name = super::selection_name(&ctx, choice);
    let detail = i18n::text(&ctx, super::description_id(choice));

    let running = page.state == State::Running && page.selection == Some(choice);

    ActionRow::new(icon(choice), &name)
        .detail(&detail)
        .show(ui, |ui| {
            if running {
                let cancel = i18n::text(&ctx, "diagnostics-cancel");
                if PillButton::new(&cancel, ButtonKind::Soft)
                    .show(ui)
                    .clicked()
                {
                    context.commands.send(DiagnosticsCommand::Cancel);
                }

                return;
            }

            // Each Collect names its report, so a screen reader tells the
            // rows' buttons apart.
            let collect = i18n::text(&ctx, "diagnostics-collect");
            let spoken = i18n::text_with(
                &ctx,
                "diagnostics-collect-name",
                &[("name", Arg::from(&name))],
            );

            // The link of an upload belongs to the report shown.
            let pressed = ui
                .enabled_ui(!page.share.running(), |ui| {
                    PillButton::new(&collect, ButtonKind::Soft).show(ui)
                })
                .inner
                .accessible_name(spoken)
                .on_disabled_hover_text(i18n::text(&ctx, "diagnostics-collect-waits"));

            if pressed.clicked() {
                context.commands.send(DiagnosticsCommand::Collect(choice));
            }
        });
}

const fn icon(choice: Selection) -> Icon {
    match choice {
        Selection::One(Collector::Inxi) => icons::COMPUTER,
        Selection::One(Collector::Health) => icons::VIEW_TASK,
        Selection::One(Collector::SystemdAnalyze) => icons::SPEEDOMETER,
        Selection::One(Collector::Journal) => icons::TEXT_X_GENERIC,
        Selection::One(Collector::PacmanLog) => icons::PACKAGE,
        Selection::One(Collector::Dmesg) => icons::UTILITIES_TERMINAL,
        Selection::All => icons::OFFICE_REPORT,
    }
}

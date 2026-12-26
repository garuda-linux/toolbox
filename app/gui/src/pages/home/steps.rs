//! The live ISO's tools.

use egui::Ui;
use toolbox_core::features::maintenance::RunNow;
use toolbox_gui_kit::widgets::{
    ActionRow, ButtonKind, PillButton, Place, Tone, card, card_row, large_heading, no_banner,
};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_services::programs::Installed;

use super::status::run_row;
use crate::command::HomeCommand;
use crate::i18n;
use crate::pages::PageContext;
use crate::pages::rows::read_again_banner;

/// The installer and the repair shell, each where its program exists.
pub fn live(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    let programs = context.home.programs;
    let installer = programs.is_some_and(|programs| programs.installer == Installed::Found);
    let chroot = programs.is_some_and(|programs| programs.chroot == Installed::Found);
    let tools = installer || chroot;
    if !tools && !context.home.programs_failed {
        return;
    }

    heading(ui, "home-live");
    ui.add_space(ui.tokens().sizes.card_gap);

    if context.home.programs_failed {
        let text = i18n::text(&ctx, "home-programs-failed");
        if read_again_banner(ui, Tone::Warning, &text, true) {
            context.commands.send(HomeCommand::Refresh);
        }

        ui.add_space(ui.tokens().sizes.card_gap);
    } else {
        no_banner(ui);
    }

    if !tools {
        return;
    }

    card(ui, |ui| {
        if installer {
            card_row(ui, Place::First, |ui| {
                let title = i18n::text(&ctx, "home-install");
                let detail = i18n::text(&ctx, "home-install-detail");
                ActionRow::new(icons::RUN_INSTALL, &title)
                    .detail(&detail)
                    .show(ui, |ui| {
                        let start = i18n::text(&ctx, "home-install-button");
                        if PillButton::new(&start, ButtonKind::Primary)
                            .show(ui)
                            .clicked()
                        {
                            context.commands.send(HomeCommand::StartInstaller);
                        }
                    });
            });
        }

        if chroot {
            let place = if installer { Place::Rest } else { Place::First };

            card_row(ui, place, |ui| {
                run_row(
                    ui,
                    context,
                    icons::UTILITIES_TERMINAL,
                    ["home-chroot", "home-chroot-detail", "home-chroot-button"],
                    RunNow::Chroot,
                );
            });
        }
    });
}

pub(super) fn heading(ui: &mut Ui, id: &str) {
    let text = i18n::text(ui.ctx(), id);
    large_heading(ui, &text, 2);
}

//! What stands above the App Catalog's chips: a category that could not be
//! loaded, a refused switch and the installed packages that cannot be read.

use egui::Ui;
use toolbox_catalog::LoadProblem;
use toolbox_core::domains::InstalledPackages;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{Tone, banner};

use super::super::PageContext;
use super::super::rows::{read_again_banner, refused_page_banner};
use super::super::toggles::{self, has_banner};
use crate::command::AppCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::page::PageId;
use crate::toggle_pages::TogglePages;

pub fn notices(ui: &mut Ui, context: &PageContext<'_>, problem: Option<&LoadProblem>) {
    let ctx = ui.ctx().clone();
    if let Some(problem) = problem {
        let reason = i18n::text(&ctx, toggles::problem_id(problem.code));
        let text = i18n::text_with(
            &ctx,
            "discover-problem-reason",
            &[("reason", Arg::from(&reason))],
        );

        banner(ui, Tone::Warning, &text, &[]);

        ui.add_space(ui.tokens().sizes.card_gap);
    }

    let refused = context
        .service::<TogglePages>()
        .app_refusal()
        .filter(|refused| has_banner(refused));

    refused_page_banner(
        ui,
        context,
        refused,
        Tone::Warning,
        (PageId::Discover, "toggles-dismiss"),
    );

    // Without the installed packages every switch shows off, and switching
    // an installed app on would queue nothing.
    if context.probed && context.snapshot.part::<InstalledPackages>().is_none() {
        let text = i18n::text(&ctx, "discover-unreadable");
        if read_again_banner(ui, Tone::Warning, &text, true) {
            context.commands.send(AppCommand::ReadSystem);
        }

        ui.add_space(ui.tokens().sizes.card_gap);
    }
}

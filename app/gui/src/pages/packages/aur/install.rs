//! The question before an AUR build: the package is built from a
//! community script on this computer, and the Console shows that script
//! before it builds, in paru's own review or the app's.

use egui::{Context, Id};
use toolbox_core::features::packages::aur::takes_split_path;
use toolbox_gui_kit::icons;
use toolbox_gui_kit::widgets::{Question, question};
use toolbox_plan::Toggle;

use super::super::PackagesPage;
use crate::command::PackagesCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;

pub fn dialog(page: &mut PackagesPage, ctx: &Context, context: &PageContext<'_>) {
    let Some(package) = &page.installing else {
        return;
    };

    let title = i18n::text_with(
        ctx,
        "packages-aur-install-title",
        &[("package", Arg::from(package.as_str()))],
    );

    let close = i18n::text(ctx, "dialog-close");
    let split = takes_split_path(context.snapshot);

    let body = if split {
        i18n::text(ctx, "packages-aur-install-body-split")
    } else {
        i18n::text(ctx, "packages-aur-install-body")
    };

    let cancel = i18n::text(ctx, "common-cancel");
    let confirm = i18n::text(ctx, "packages-aur-install-confirm");
    let texts = Question {
        icon: Some(icons::RUN_BUILD),
        ..Question::danger(&title, &close, &body, &cancel, &confirm)
    };

    let asked = question(
        ctx,
        Id::unique("toolbox_gui::packages::aur::install"),
        texts,
    );

    if asked.is_confirmed() {
        context.commands.send(PackagesCommand::ToggleAur {
            package: package.clone(),
            wish: Toggle::On,
        });
    }

    if asked.is_done() {
        page.installing = None;
    }
}

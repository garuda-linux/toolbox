//! The question before a removal: what `pacman -Rns` takes along, the
//! dependencies nothing else needs. pacman lists the real set in the
//! Console. A package that installed ones need gets no question, as pacman
//! refuses its removal: the dialog names those instead.

use egui::{Context, Id, Label, Ui};
use toolbox_core::ChangeSet;
use toolbox_core::features::packages::graph::{Graph, Removal};
use toolbox_core::features::packages::list::Catalog;
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, Confirmation, DialogWidth, Modal, PillButton, TextRow, TextRows, confirm_buttons,
    pill_width, rich, right_buttons,
};
use toolbox_gui_kit::{UiExt as _, tokens};
use toolbox_plan::{PackageName, Toggle};

use super::PackagesPage;
use crate::command::PackagesCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;

const LIST_HEIGHT: f32 = 240.0;

/// Works out who needs `package` and what goes along once, when the
/// question opens.
pub fn ask(page: &mut PackagesPage, package: PackageName, catalog: &Catalog, changes: &ChangeSet) {
    page.removing = Some(Removal::of(package, &Graph::new(catalog.local()), changes));
}

pub fn dialog(page: &mut PackagesPage, ctx: &Context, context: &PageContext<'_>) {
    let Some(removal) = &page.removing else {
        return;
    };

    let tokens = tokens::current(ctx);
    let name = removal.package.as_str();
    let package = [("package", Arg::from(name))];
    let needed = !removal.required.is_empty();
    let title_id = if needed {
        "packages-remove-needed-title"
    } else {
        "packages-remove-title"
    };

    let title = i18n::text_with(ctx, title_id, &package);
    let close = i18n::text(ctx, "dialog-close");
    let body = |ui: &mut Ui| {
        if needed {
            let count = [("count", Arg::from(removal.required.len()))];
            let intro = i18n::text_with(ctx, "packages-remove-required", &count);
            names(ui, &intro, &removal.package, &removal.required);
            return;
        }

        if removal.along.is_empty() {
            let alone = i18n::text(ctx, "packages-remove-alone");
            ui.add(Label::new(rich(ui, &alone, Weight::Regular, BODY, tokens.text)).wrap());
        } else {
            let count = [("count", Arg::from(removal.along.len()))];
            let intro = i18n::text_with(ctx, "packages-remove-along", &count);
            names(ui, &intro, &removal.package, &removal.along);
        }

        ui.add_space(ui.tokens().sizes.control_gap);
        let note = i18n::text(ctx, "packages-remove-note");
        ui.add(Label::new(rich(ui, &note, Weight::Plain, BODY, tokens.secondary)).wrap());
    };

    let modal = Modal::new(Id::unique("toolbox_gui::packages::remove"), &title)
        .title_bar(&close)
        .width(DialogWidth::Small)
        .show_answered(ctx, body, |ui| {
            ui.add_space(ui.tokens().sizes.card_gap);
            if needed {
                return close_button(ui, &close);
            }

            confirm_buttons(
                ui,
                &i18n::text(ctx, "common-cancel"),
                &i18n::text(ctx, "packages-remove-confirm"),
                ButtonKind::Danger,
            )
        });

    match modal.inner {
        Some(Confirmation::Confirmed) => {
            context.commands.send(PackagesCommand::Toggle {
                package: removal.package.clone(),
                wish: Toggle::Off,
            });
            page.removing = None;
        }
        Some(Confirmation::Cancelled) => page.removing = None,
        None if modal.closed => page.removing = None,
        None => {}
    }
}

/// The only answer while other packages need this one.
fn close_button(ui: &mut Ui, close: &str) -> Option<Confirmation> {
    let width = pill_width(ui, close);
    let closed = right_buttons(ui, &[width], |ui| {
        PillButton::new(close, ButtonKind::Primary)
            .show(ui)
            .clicked()
    });

    closed.then_some(Confirmation::Cancelled)
}

/// `intro`, then `packages` in a box that scrolls once they are many.
fn names(ui: &mut Ui, intro: &str, package: &PackageName, packages: &[PackageName]) {
    let tokens = tokens::current(ui.ctx());
    ui.add(Label::new(rich(ui, intro, Weight::Regular, BODY, tokens.text)).wrap());
    ui.add_space(tokens.sizes.control_gap);
    let rows = TextRows {
        salt: "packages-remove-names",
        subject: package.as_str(),
        name: intro,
        max_height: LIST_HEIGHT,
    };

    rows.show(ui, packages.len(), |index| {
        TextRow::Plain(packages.get(index).map_or("", PackageName::as_str))
    });
}

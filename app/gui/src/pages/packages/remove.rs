//! The question before a removal: what `pacman -Rns` takes along, the
//! dependencies nothing else needs. pacman lists the real set in the
//! Console. A package that installed ones need gets no question, as pacman
//! refuses its removal: the dialog names those instead.

use egui::{Context, Id, Label, ScrollArea, Ui};
use toolbox_core::ChangeSet;
use toolbox_core::features::packages::graph::{Graph, Removal};
use toolbox_core::features::packages::list::Catalog;
use toolbox_gui_kit::fonts::{BODY, Weight, font};
use toolbox_gui_kit::theme::show_scroll_rows;
use toolbox_gui_kit::widgets::{
    ButtonKind, Confirmation, DialogWidth, Modal, confirm_buttons, pill_button, pill_width, rich,
    right_buttons,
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
    let modal = Modal::new(Id::unique("toolbox_gui::packages::remove"), &title)
        .title_bar(&close)
        .width(DialogWidth::Small)
        .show(ctx, |ui| {
            if needed {
                return still_needed(ui, removal, &close);
            }

            if removal.along.is_empty() {
                let alone = i18n::text(ctx, "packages-remove-alone");
                ui.add(Label::new(rich(ui, &alone, Weight::Regular, BODY, tokens.text)).wrap());
            } else {
                let count = removal.along.len();
                let intro =
                    i18n::text_with(ctx, "packages-remove-along", &[("count", Arg::from(count))]);

                names(ui, &intro, &removal.along, "packages-remove-along-list");
            }

            ui.add_space(ui.tokens().sizes.control_gap);
            let note = i18n::text(ctx, "packages-remove-note");
            ui.add(Label::new(rich(ui, &note, Weight::Regular, BODY, tokens.secondary)).wrap());
            ui.add_space(ui.tokens().sizes.card_gap);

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

/// Who needs the package, with Close as the only answer.
fn still_needed(ui: &mut Ui, removal: &Removal, close: &str) -> Option<Confirmation> {
    let count = [("count", Arg::from(removal.required.len()))];
    let intro = i18n::text_with(ui.ctx(), "packages-remove-required", &count);
    names(
        ui,
        &intro,
        &removal.required,
        "packages-remove-required-list",
    );
    ui.add_space(ui.tokens().sizes.card_gap);
    let width = pill_width(ui, close);
    let closed = right_buttons(ui, &[width], |ui| {
        pill_button(ui, close, ButtonKind::Primary).clicked()
    });

    closed.then_some(Confirmation::Cancelled)
}

/// `intro`, then `packages` in a box that scrolls once they are many and
/// lays out only those in sight.
fn names(ui: &mut Ui, intro: &str, packages: &[PackageName], salt: &str) {
    let tokens = tokens::current(ui.ctx());
    ui.add(Label::new(rich(ui, intro, Weight::Regular, BODY, tokens.text)).wrap());
    ui.add_space(ui.tokens().sizes.control_gap);
    let font = font(ui.style(), Weight::Medium, BODY);
    let height = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let area = ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink([false, true])
        .max_height(LIST_HEIGHT);

    show_scroll_rows(ui, area, height, packages.len(), |ui, shown| {
        for package in packages.get(shown).unwrap_or_default() {
            let name = rich(ui, package.as_str(), Weight::Medium, BODY, tokens.text);
            ui.add(Label::new(name).truncate());
        }
    });
}

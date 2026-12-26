//! The AUR chip: the AUR's copy searched in the order people look for a
//! package, one row per package, only the visible ones laid out, and the
//! question before a build. Repository and AUR packages never share a
//! list.

pub mod install;
pub mod row;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Color32, Label, Sense, Ui, WidgetInfo, vec2};
use toolbox_core::features::packages::list::{Catalog, Filter};
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::row_cache::Same;
use toolbox_gui_kit::widgets::{
    Tone, banner, line, loading_indicator, no_banner, rich, text_button,
};
use toolbox_gui_kit::{UiExt as _, tokens};

use self::row::AurRow;
use super::{PackagesPage, Side};
use crate::command::{PackagesCommand, Reveal};
use crate::i18n::Arg;
use crate::packages::Packages;
use crate::pages::PageContext;
use crate::read::Read;
use crate::{dates, i18n};

/// The places of the AUR rows under the search, once the copy is read.
/// The chip asks for the copy the first time it shows, never before:
/// reading it may download the dump.
pub(super) fn rows_of(
    page: &mut PackagesPage,
    context: &PageContext<'_>,
) -> Option<Arc<Vec<usize>>> {
    if page.filter == Filter::Aur && !page.aur_asked {
        page.aur_asked = true;

        context.commands.send(PackagesCommand::OpenAur);
    }

    let catalog = context.service::<Packages>().aur().known()?;
    let search = &page.search;
    Some(page.aur_view.get(&[search], Same::of(catalog), || {
        let _build = tracing::trace_span!("filter aur packages").entered();
        catalog.view(search)
    }))
}

/// The AUR is off: one line under the chips with the way to turn it on.
pub(super) fn off_hint(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    let tokens = tokens::current(&ctx);
    under_chips(ui, |ui| {
        let hint = i18n::text(&ctx, "packages-aur-off");
        on_link_baseline(ui, &hint, tokens.secondary);
        let link = i18n::text(&ctx, "packages-aur-off-settings");
        if text_button(ui, &link, &link).clicked() {
            context.commands.send(Reveal::AurSetting);
        }
    });
}

/// egui centres the smaller line in the link's row, off the link's baseline.
fn on_link_baseline(ui: &mut Ui, text: &str, colour: Color32) {
    let link = line(ui, "H", Weight::Medium, BODY, Color32::PLACEHOLDER);
    let own = line(ui, "H", Weight::Plain, SMALL, Color32::PLACEHOLDER);
    let drop = link.mesh_bounds.bottom() - own.mesh_bounds.bottom();

    let galley = line(ui, text, Weight::Plain, SMALL, colour);
    let size = vec2(galley.size().x, link.size().y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));

    let at = rect.min + vec2(0.0, drop);
    ui.painter().galley(at, galley, colour);
}

/// The line under the chips, one height in either view, so its text and
/// the list under it stay put when the setting changes.
fn under_chips(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(ui.tokens().sizes.tight_gap);
    super::text_line(ui, add);
}

pub fn body(
    page: &mut PackagesPage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    repo: &Catalog,
    places: Option<&[usize]>,
) {
    let ctx = ui.ctx().clone();
    let catalog = match context.service::<Packages>().aur() {
        Read::Known(catalog) => Arc::clone(catalog),
        Read::NotAsked | Read::Loading => {
            ui.vertical_centered(|ui| {
                loading_indicator(ui, &i18n::text(&ctx, "packages-aur-loading"));
            });
            return;
        }
        // No Read again: the copy downloads at most once a day, a click
        // would only read the same answer.
        Read::Unavailable => {
            banner(
                ui,
                Tone::Warning,
                &i18n::text(&ctx, "packages-aur-waiting"),
                &[],
            );
            return;
        }
        Read::Failed => {
            banner(
                ui,
                Tone::Warning,
                &i18n::text(&ctx, "packages-aur-failed"),
                &[],
            );
            return;
        }
    };

    let places = places.unwrap_or_default();
    if places.is_empty() {
        super::list::nothing(page, ui);
        return;
    }

    let shown = super::list::Picked {
        places,
        entries: catalog.entries(),
        row: |entry| AurRow { entry, repo },
    };

    let list = i18n::text(&ctx, "packages-filter-aur");
    if let Some(package) = super::list::shown_rows(
        page,
        ui,
        context,
        &shown,
        "packages-aur",
        list.as_ref(),
        Side::Aur,
    ) {
        page.open(&package, Side::Aur, context);
    }
}

/// Where the list comes from and what its packages are, one line under
/// the chips as [`off_hint`] is, once the copy is read.
pub fn note(ui: &mut Ui, context: &PageContext<'_>) {
    let Some(catalog) = context.service::<Packages>().aur().known() else {
        return;
    };

    let ctx = ui.ctx().clone();
    let tokens = tokens::current(&ctx);
    let text = i18n::text_with(
        &ctx,
        "packages-aur-note",
        &[("date", Arg::from(&dates::day(&ctx, catalog.downloaded())))],
    );

    let stale = catalog
        .stale()
        .then(|| i18n::text(&ctx, "packages-aur-stale"));

    let again = i18n::text(&ctx, "common-read-again");

    // Cut to one line, so the list below keeps its place.
    under_chips(ui, |ui| {
        let note = rich(ui, &text, Weight::Plain, SMALL, tokens.secondary);
        ui.add(Label::new(note).truncate());
    });

    // Its own row, so the banner is not squeezed beside the date.
    if let Some(stale) = stale {
        ui.add_space(tokens.sizes.card_gap);
        if banner(ui, Tone::Warning, &stale, &[again.as_ref()]).value == Some(0) {
            context.commands.send(PackagesCommand::Refresh);
        }
    } else {
        no_banner(ui);
    }
}

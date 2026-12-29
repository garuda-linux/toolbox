mod aur;
mod below;
mod facts;
mod relations;
#[cfg(test)]
mod tests;

use std::sync::Arc;

pub use below::{FileRows, HistoryRows};
use egui::{Context, Ui};
pub use facts::FactRows;
pub use relations::TargetRows;
use toolbox_core::features::packages::list::Catalog;
use toolbox_gui_kit::row_cache::Same;
use toolbox_gui_kit::widgets::{ButtonKind, empty_state, loading_indicator, padded_card};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_plan::PackageName;
use toolbox_state::packages::PackageDetails;

use super::row::{self, Act, PackageRow, Row};
use super::{PackagesPage, Side};
use crate::artwork::Artwork;
use crate::command::PackagesCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::packages::{Details, Packages};
use crate::pages::PageContext;
use crate::pages::details::{self, BackTexts, Heading, HeadingButton, HeadingLine, Pressed};
use crate::pages::rows::{Initial, Look, package_picture};
use crate::read::Read;

/// The details' heading, with the back button when it leads somewhere and,
/// beside the list, the button that closes them.
fn header_of<R>(
    page: &mut PackagesPage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    package: &PackageName,
    shown: Option<R>,
) where
    R: PackageRow,
{
    let ctx = ui.ctx().clone();
    let button = shown.map(|shown| row::button_text(ui, context, &shown));
    let act = button.as_ref().map(|(_, act)| *act);
    let focused = core::mem::take(&mut page.focus_back);

    let heading = Heading {
        title: package.as_str(),
        back: (page.narrow || !page.trail.is_empty()).then(|| back_texts(page, &ctx, focused)),
        button: button.map(|(text, leads_to)| HeadingButton {
            text,
            kind: strength(leads_to),
            enabled: row::acts(context),
        }),
        reading: Some(context.service::<Packages>().reading()),
        closes: !page.narrow,
        line: shown.map_or_else(HeadingLine::default, |shown| HeadingLine {
            text: Some(shown.header_line(&ctx)),
            state: row::state_word(context, &shown).map(|(id, tone)| (i18n::text(&ctx, id), tone)),
        }),
    };

    let pressed = heading.show(ui, |ui, at| {
        package_picture(
            ui,
            context.service::<Artwork>().pictures(),
            Some(package),
            Initial::named(package),
            at,
        );
    });

    match pressed {
        Some(Pressed::Button) => {
            if let (Some(shown), Some(act)) = (shown, act) {
                shown.act(page, context, act);
            }
        }
        Some(Pressed::Refresh) => context.commands.send(PackagesCommand::Refresh),
        Some(Pressed::Close) => page.close(),
        Some(Pressed::Back) => page.back(context),
        None => {}
    }
}

/// Back names the package it returns to, or the list.
fn back_texts(page: &PackagesPage, ctx: &Context, focused: bool) -> BackTexts {
    let (text, name) = page.trail.last().map_or_else(
        || {
            (
                i18n::text(ctx, "packages-back"),
                i18n::text(ctx, "packages-back-name"),
            )
        },
        |(previous, _)| {
            let to = [("package", Arg::from(previous.as_str()))];
            (
                i18n::text_with(ctx, "packages-back-to", &to),
                i18n::text_with(ctx, "packages-back-to-name", &to),
            )
        },
    );

    BackTexts {
        text: text.into_owned(),
        name: name.into_owned(),
        focused,
    }
}

/// Installing is what a package's page leads to, so it is the page's one
/// Primary. Remove opens a question and Unqueue is a peer of the queue,
/// both stay Soft.
const fn strength(act: Act) -> ButtonKind {
    match act {
        Act::Install => ButtonKind::Primary,
        Act::Remove | Act::TakeBack(_) => ButtonKind::Soft,
    }
}

pub fn body(page: &mut PackagesPage, ui: &mut Ui, context: &PageContext<'_>) {
    let Some((package, side)) = page.open.clone() else {
        return;
    };

    match side {
        Side::Aur => {
            aur::header(page, ui, context, &package);
            aur::body(page, ui, context, &package);
            return;
        }
        Side::Repositories => {}
    }

    let catalog = catalog(context);
    let entry = catalog.as_ref().and_then(|catalog| catalog.entry(&package));
    let shown = catalog
        .as_deref()
        .zip(entry)
        .map(|(catalog, entry)| Row { entry, catalog });

    header_of(page, ui, context, &package, shown);

    let Some(details) = context
        .service::<Packages>()
        .details()
        .filter(|details| details.package == package)
    else {
        loading(ui);
        return;
    };

    match &details.info {
        Read::NotAsked | Read::Loading => loading(ui),
        Read::Unavailable | Read::Failed => {
            super::list::unreadable(ui, context, "packages-details-failed");
        }
        Read::Known(None) => gone(ui, &package),
        Read::Known(Some(info)) => {
            columns(ui, page, context, catalog.as_ref(), details, info);
            if info.installed.is_some() {
                group_gap(ui);
                below::files(page, ui, context, details, info);
            }

            group_gap(ui);
            below::history(page, ui, context, details);
        }
    }
}

fn columns(
    ui: &mut Ui,
    page: &mut PackagesPage,
    context: &PageContext<'_>,
    catalog: Option<&Arc<Catalog>>,
    details: &Arc<Details>,
    info: &PackageDetails,
) {
    let facts = page.facts.get(&[], (Same::of(details), Look::of(ui)), || {
        let _build = tracing::trace_span!("build facts").entered();
        facts::facts(ui.ctx(), info)
    });

    let targets = page
        .targets
        .get(&[], (Same::of(details), catalog.map(Same::of)), || {
            relations::resolve(catalog.map(Arc::as_ref), info)
        });

    let unfolded = &mut page.unfolded;
    let opened = stacked_cards(
        ui,
        |ui| {
            details::description(ui, &info.description);
            details::grid(ui, &facts);
        },
        |ui| relations::show(ui, unfolded, &targets, info),
    );

    if let Some(package) = opened {
        page.follow(&package, Side::Repositories, context);
    }
}

/// The facts and the relations, each in its own card, one under the other.
/// Returns the package whose name was clicked.
fn stacked_cards(
    ui: &mut Ui,
    top: impl FnOnce(&mut Ui),
    bottom: impl FnOnce(&mut Ui) -> Option<PackageName>,
) -> Option<PackageName> {
    padded_card(ui, top);
    ui.add_space(ui.tokens().sizes.card_gap);
    padded_card(ui, bottom).inner
}

fn group_gap(ui: &mut Ui) {
    ui.add_space(ui.tokens().sizes.section_gap);
}

fn catalog(context: &PageContext<'_>) -> Option<Arc<Catalog>> {
    context
        .service::<Packages>()
        .index()
        .known()
        .map(Arc::clone)
}

fn loading(ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        loading_indicator(ui, &i18n::text(ui.ctx(), "packages-details-loading"));
    });
}

/// A database no longer has the package, such as after a removal.
fn gone(ui: &mut Ui, package: &PackageName) {
    let ctx = ui.ctx().clone();
    let title = i18n::text_with(
        &ctx,
        "packages-gone",
        &[("package", Arg::from(package.as_str()))],
    );

    empty_state(
        ui,
        icons::REPOSITORY,
        &title,
        &i18n::text(&ctx, "packages-gone-detail"),
    );

    ui.add_space(ui.tokens().sizes.card_gap);
}

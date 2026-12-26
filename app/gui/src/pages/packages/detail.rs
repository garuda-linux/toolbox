mod aur;
mod back;
mod below;
mod facts;
mod relations;
#[cfg(test)]
mod tests;
mod title;

use std::sync::Arc;

use back::Back;
pub use below::{FileRows, HistoryRows};
use egui::{Align, Layout, Ui, vec2};
pub use facts::FactRows;
pub use relations::TargetRows;
use title::{title_picture, title_picture_width};
use toolbox_core::features::packages::list::Catalog;
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::row_cache::Same;
use toolbox_gui_kit::widgets::{
    ButtonKind, PageHeader, empty_state, icon_button, icon_button_width, loading_indicator,
    padded_card, pill_width, rich, status_dot,
};
use toolbox_gui_kit::{UiExt as _, icons, tokens};
use toolbox_plan::PackageName;
use toolbox_state::packages::PackageDetails;

use super::row::{self, Act, PackageRow, Row};
use super::{PackagesPage, Side};
use crate::command::PackagesCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::packages::{Details, Packages};
use crate::pages::rows::Look;
use crate::pages::{PageContext, header};
use crate::read::Read;

/// An icon button at the end of the details' heading.
enum HeaderIcon {
    Refresh,
    Close,
}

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
    let button = shown.map(|shown| row::button_text(ui, context, &shown));

    // The row's item spacing follows the button before the card gap does.
    let button_width = button.as_ref().map_or(0.0, |(text, _)| {
        pill_width(ui, text) + ui.spacing().item_spacing.x + ui.tokens().sizes.card_gap
    });

    let close_width = if closes(page) {
        ui.spacing().item_spacing.x + icon_button_width()
    } else {
        0.0
    };

    let trailing = button_width + icon_button_width() + close_width;
    let back = Back::new(page, ui, trailing);
    let back_shown = page.narrow || !page.trail.is_empty();

    let focus_back = core::mem::take(&mut page.focus_back);
    let mut back_pressed = false;
    let mut clicked = None;
    ui.horizontal_top(|line| {
        line.vertical(|column| {
            let gap = column.tokens().sizes.text_to_control;
            let before = if back_shown { back.width + gap } else { 0.0 };
            let lead = before + title_picture_width(column);
            PageHeader::new(package.as_str(), "")
                .leading(lead, |leading| {
                    if back_shown {
                        let row = leading.tokens().sizes.toolbar_height;
                        leading.allocate_ui_with_layout(
                            vec2(back.width, row),
                            Layout::left_to_right(Align::Center),
                            |back_ui| back_pressed = back.show(back_ui, focus_back),
                        );

                        leading.add_space(gap);
                    }

                    title_picture(leading, context, package);
                })
                .trailing(trailing, |actions| {
                    if let (Some(shown), Some((text, act))) = (shown, &button) {
                        if row::action(actions, context, &shown, text, strength(*act)) {
                            shown.act(page, context, *act);
                        }

                        actions.add_space(actions.tokens().sizes.card_gap);
                    }

                    clicked = icon_buttons(actions, context, closes(page));
                })
                .show(column);

            if let Some(shown) = shown {
                facts_line(column, context, &shown);
            }
        });
    });

    match clicked {
        Some(HeaderIcon::Refresh) => context.commands.send(PackagesCommand::Refresh),
        Some(HeaderIcon::Close) => page.close(),
        None => {}
    }

    if back_pressed {
        page.back(context);
    }
}

/// In one column Back leaves the details, so only those beside the list close.
const fn closes(page: &PackagesPage) -> bool {
    !page.narrow
}

fn icon_buttons(ui: &mut Ui, context: &PageContext<'_>, closes: bool) -> Option<HeaderIcon> {
    let reading = context.service::<Packages>().reading();
    let refresh = header::read_again(ui, reading).then_some(HeaderIcon::Refresh);
    if !closes {
        return refresh;
    }

    let name = i18n::text(ui.ctx(), "packages-close");
    let close = icon_button(ui, icons::WINDOW_CLOSE, &name).clicked();
    close.then_some(HeaderIcon::Close).or(refresh)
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

fn facts_line<R>(ui: &mut Ui, context: &PageContext<'_>, shown: &R)
where
    R: PackageRow,
{
    let ctx = ui.ctx().clone();
    let tokens = tokens::current(&ctx);
    let text = shown.header_line(&ctx);

    ui.horizontal(|ui| {
        ui.label(rich(ui, &text, Weight::Plain, SMALL, tokens.secondary));
        if let Some((id, tone)) = row::state_word(context, shown) {
            status_dot(ui, &i18n::text(&ctx, id), tone);
        }
    });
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
            columns(ui, page, context, catalog.as_ref(), (details, info));
            if info.installed.is_some() {
                group_gap(ui);
                below::files(page, ui, context, (details, info));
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
    (details, info): (&Arc<Details>, &PackageDetails),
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
            facts::description(ui, &info.description);
            facts::grid(ui, &facts);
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

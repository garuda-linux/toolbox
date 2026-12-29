//! The details of one app beside its list, laid out as the Packages page's:
//! the name with the button that installs or removes the app, its version
//! and state, then its description, its packages and its website.

use core::mem;

use egui::{Context, Ui};
use toolbox_core::features::discover::package;
use toolbox_core::features::discover::view::Shown;
use toolbox_core::features::packages::detail::web_address;
use toolbox_core::features::packages::list::Catalog;
use toolbox_core::features::toggles;
use toolbox_core::features::toggles::shown::Control;
use toolbox_gui_kit::row_cache::Same;
use toolbox_gui_kit::widgets::{ButtonKind, padded_card};
use toolbox_plan::{EntryId, PackageName};
use toolbox_state::packages::Origin;

use super::app_row::AppRow;
use super::{DiscoverPage, row};
use crate::i18n;
use crate::i18n::Arg;
use crate::packages::Packages;
use crate::pages::PageContext;
use crate::pages::details::{
    BackTexts, Fact, Heading, HeadingButton, HeadingLine, Pressed, Value, description, grid, web,
};
use crate::pages::packages::version_line;
use crate::pages::rows::Look;
use crate::pages::toggles::control;

/// The app the details show, as its row shows it, the whole description
/// (the row cuts it) and what the index says of its packages.
#[derive(Debug)]
pub(super) struct Detail {
    row: AppRow,
    text: String,
    /// `None` while the index does not know the package.
    version: Option<String>,
    facts: Vec<Fact>,
}

/// The details of the app `id`, built when the app, the queue or the index
/// changes.
fn build(
    ui: &Ui,
    context: &PageContext<'_>,
    catalog: Option<&Catalog>,
    id: &EntryId,
) -> Option<Detail> {
    let hit = context
        .catalogs
        .apps
        .apps
        .all()
        .find(|hit| hit.entry.id() == id)?;

    let ctx = ui.ctx();
    let state = toggles::state(hit.catalog, hit.entry, context.snapshot, context.changes);
    let main = package(hit.entry);
    let packages: Vec<_> = main
        .into_iter()
        .chain(hit.entry.also())
        .map(|name| package_text(ctx, catalog, name))
        .collect();

    let listed = (!packages.is_empty()).then(|| {
        Fact::new(
            ctx,
            "discover-details-packages",
            Value::Plain(packages.join("\n")),
        )
    });

    let website = hit.entry.url().map(|url| {
        Fact::new(
            ctx,
            "discover-details-website",
            web(url.as_str(), web_address),
        )
    });

    Some(Detail {
        row: AppRow::of(ui, &Shown { hit, state }, ""),
        text: hit.entry.description().to_owned(),
        version: main
            .and_then(|name| catalog?.entry(name))
            .map(|entry| version_line(ctx, entry)),
        facts: listed.into_iter().chain(website).collect(),
    })
}

/// The package with its repository, when the index knows it.
fn package_text(ctx: &Context, catalog: Option<&Catalog>, name: &PackageName) -> String {
    let origin = catalog
        .and_then(|catalog| catalog.entry(name))
        .map(|entry| &entry.origin);

    match origin {
        Some(Origin::Repository(repository)) => i18n::text_with(
            ctx,
            "discover-package-from",
            &[
                ("package", Arg::from(name.as_str())),
                ("repository", Arg::from(repository.as_str())),
            ],
        )
        .into_owned(),
        Some(Origin::Foreign | Origin::Unread) | None => name.as_str().to_owned(),
    }
}

/// Draws the details of the open app.
pub fn body(page: &mut DiscoverPage, ui: &mut Ui, context: &PageContext<'_>) {
    let Some(open) = page.open.as_ref() else {
        return;
    };

    let catalog = context.service::<Packages>().index().known();
    let rest = (
        Same::of(context.snapshot),
        context.revision,
        catalog.map(Same::of),
        Look::of(ui),
    );

    let built = page.detail.get(&[open.as_str()], rest, || {
        build(ui, context, catalog.map(AsRef::as_ref), open)
    });

    let Some(detail) = (*built).as_ref() else {
        page.open = None;
        return;
    };

    let focused = mem::take(&mut page.focus_back);
    let back = page.narrow.then(|| back_texts(ui.ctx(), focused));
    match heading(ui, context, detail, back) {
        Some(Pressed::Button) => row::send_toggle(context, &detail.row),
        Some(Pressed::Back | Pressed::Close) => page.close(),
        Some(Pressed::Refresh) | None => {}
    }

    padded_card(ui, |ui| {
        description(ui, &detail.text);
        grid(ui, &detail.facts);
    });
}

/// Only a narrow page replaces the list with the details, so only there does
/// a Back have to take the reader out of them. Beside the list they close.
fn heading(
    ui: &mut Ui,
    context: &PageContext<'_>,
    detail: &Detail,
    back: Option<BackTexts>,
) -> Option<Pressed> {
    let ctx = ui.ctx().clone();
    let row = &detail.row;
    let heading = Heading {
        title: &row.title,
        button: Some(HeadingButton {
            text: control::button_text(&ctx, row.control, row.on),
            kind: strength(row.control),
            enabled: row::acts(context, row),
        }),
        reading: None,
        closes: back.is_none(),
        back,
        line: HeadingLine {
            text: detail.version.clone(),
            state: row.note.clone(),
        },
    };

    heading.show(ui, |ui, at| row::picture(ui, context, row, at))
}

fn back_texts(ctx: &Context, focused: bool) -> BackTexts {
    BackTexts {
        text: i18n::text(ctx, "discover-back").into_owned(),
        name: i18n::text(ctx, "discover-back-name").into_owned(),
        focused,
    }
}

/// Installing is what the details lead to, so it is their one Primary.
const fn strength(control: Control) -> ButtonKind {
    match control {
        Control::Install => ButtonKind::Primary,
        Control::Remove | Control::TakeBack | Control::Switch => ButtonKind::Soft,
    }
}

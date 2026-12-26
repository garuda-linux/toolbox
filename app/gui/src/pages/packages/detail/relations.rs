//! The right column of the detail page: what the package depends on,
//! what requires it and what it can use, each with its count. A name a
//! known package answers to opens that package. Long lists show their
//! first names and "+N more", the sonames of libraries wait behind
//! "+N libraries".

use std::collections::BTreeMap;

use egui::{Label, Ui};
use toolbox_core::features::packages::detail::{NAMES_SHOWN, by_kind, shown, target};
use toolbox_core::features::packages::list::Catalog;
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::{TextRow, TextRows, minor_heading, rich, text_button};
use toolbox_gui_kit::{UiExt as _, tokens};
use toolbox_plan::PackageName;
use toolbox_state::packages::{OptionalDependency, PackageDetails};
use toolbox_text::OutsideText;

use super::super::{Unfolded, text_line};
use crate::i18n;
use crate::i18n::Arg;
use crate::packages::Details;

/// A box of names is at most this tall, so the parts under it stay in reach.
const NAMES_HEIGHT: f32 = 240.0;

/// The package each name in the details leads to, as the catalog answers.
type Targets = BTreeMap<String, PackageName>;

/// The targets of the shown details, keyed by them and the catalog they
/// were resolved against.
pub type TargetRows = RowCache<(Same<Details>, Option<Same<Catalog>>), Targets>;

/// The ids of the button's text and of its name for screen readers.
#[derive(Clone, Copy, Debug)]
struct ShowAll<'a> {
    text_id: &'a str,
    name_id: &'a str,
}

/// Resolves every name the details show once, as a provides lookup scans
/// the installed packages.
pub fn resolve(catalog: Option<&Catalog>, info: &PackageDetails) -> Targets {
    let Some(catalog) = catalog else {
        return Targets::new();
    };

    info.depends
        .iter()
        .map(String::as_str)
        .chain(info.required_by.iter().map(OutsideText::as_str))
        .chain(info.optional.iter().map(|value| value.name.as_str()))
        .filter_map(|value| Some((value.to_owned(), target(catalog, value)?)))
        .collect()
}

/// Returns the package whose name was clicked.
pub fn show(
    ui: &mut Ui,
    unfolded: &mut Unfolded,
    targets: &Targets,
    info: &PackageDetails,
) -> Option<PackageName> {
    let gap = gap(ui);
    let lookup = |value: &str| targets.get(value).cloned();

    let depends = dependencies(ui, &info.depends, &lookup, unfolded);

    ui.add_space(gap);

    let required = names(
        ui,
        "packages-required-by",
        &info.name,
        &info.required_by,
        &lookup,
        &mut unfolded.required_by,
    );

    ui.add_space(gap);
    let optional = optional(ui, &info.optional, &lookup, &mut unfolded.optional);

    depends.or(required).or(optional)
}

pub fn gap(ui: &Ui) -> f32 {
    ui.tokens().sizes.section_gap / 2.0
}

/// What the package depends on: the packages with "+N more", then the
/// sonames of its libraries behind "+N libraries", as they only repeat
/// what the packages bring.
pub fn dependencies<T>(
    ui: &mut Ui,
    values: &[T],
    lookup: &dyn Fn(&str) -> Option<PackageName>,
    unfolded: &mut Unfolded,
) -> Option<PackageName>
where
    T: AsRef<str>,
{
    if !headed(ui, "packages-depends", values.len()) {
        return None;
    }

    let kinds = by_kind(values);
    let part = shown(&kinds.packages, NAMES_SHOWN, unfolded.depends);
    let mut opened = None;
    text_line(ui, |ui| {
        ui.spacing_mut().item_spacing.x = ui.tokens().sizes.card_gap;
        opened = linked(ui, part.items, lookup);

        more(ui, part.hidden, &mut unfolded.depends);
        if kinds.libraries.is_empty() {
            return;
        }
        if !unfolded.libraries {
            libraries(ui, kinds.libraries.len(), &mut unfolded.libraries);
            return;
        }

        let library = linked(ui, &kinds.libraries, lookup);
        opened = opened.take().or(library);
    });

    opened
}

/// The names of the part `id` of the details of `package`. One that `lookup`
/// answers is a link to its package. A long list that shows `all` stands in a
/// box that scrolls on its own.
pub fn names<T>(
    ui: &mut Ui,
    id: &str,
    package: &PackageName,
    values: &[T],
    lookup: &dyn Fn(&str) -> Option<PackageName>,
    all: &mut bool,
) -> Option<PackageName>
where
    T: AsRef<str>,
{
    if !headed(ui, id, values.len()) {
        return None;
    }
    if *all && values.len() > NAMES_SHOWN {
        return name_rows(ui, id, package, values, lookup);
    }

    let part = shown(values, NAMES_SHOWN, *all);
    let mut opened = None;
    text_line(ui, |ui| {
        ui.spacing_mut().item_spacing.x = ui.tokens().sizes.card_gap;
        opened = linked(ui, part.items, lookup);
        more(ui, part.hidden, all);
    });

    opened
}

/// One name per line, only those in sight laid out.
fn name_rows<T>(
    ui: &mut Ui,
    id: &str,
    package: &PackageName,
    values: &[T],
    lookup: &dyn Fn(&str) -> Option<PackageName>,
) -> Option<PackageName>
where
    T: AsRef<str>,
{
    let title = i18n::text(ui.ctx(), id);
    let rows = TextRows {
        salt: id,
        subject: package.as_str(),
        name: &title,
        max_height: NAMES_HEIGHT,
    };

    let value = |index: usize| values.get(index).map_or("", AsRef::as_ref);
    let pressed = rows.show(ui, values.len(), |index| {
        let name = value(index);
        if lookup(name).is_some() {
            TextRow::Button(name)
        } else {
            TextRow::Plain(name)
        }
    })?;

    lookup(value(pressed))
}

pub fn optional(
    ui: &mut Ui,
    values: &[OptionalDependency],
    lookup: &dyn Fn(&str) -> Option<PackageName>,
    all: &mut bool,
) -> Option<PackageName> {
    if !headed(ui, "packages-optional", values.len()) {
        return None;
    }

    let tokens = tokens::current(ui.ctx());
    let part = shown(values, NAMES_SHOWN, *all);
    let mut opened = None;
    for value in part.items {
        text_line(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let clicked = name(ui, value.name.as_str(), lookup);
            opened = opened.take().or(clicked);

            if !value.reason.is_empty() {
                let reason = format!(": {}", value.reason);
                ui.add(Label::new(rich(ui, &reason, Weight::Plain, BODY, tokens.secondary)).wrap());
            }
        });
    }

    more(ui, part.hidden, all);
    opened
}

/// The names of a line. Returns the package whose name was clicked.
fn linked<T>(
    ui: &mut Ui,
    values: &[T],
    lookup: &dyn Fn(&str) -> Option<PackageName>,
) -> Option<PackageName>
where
    T: AsRef<str>,
{
    let mut opened = None;
    for value in values {
        let clicked = name(ui, value.as_ref(), lookup);
        opened = opened.or(clicked);
    }

    opened
}

fn name(
    ui: &mut Ui,
    value: &str,
    lookup: &dyn Fn(&str) -> Option<PackageName>,
) -> Option<PackageName> {
    let Some(package) = lookup(value) else {
        let tokens = tokens::current(ui.ctx());
        ui.label(rich(ui, value, Weight::Regular, BODY, tokens.text));
        return None;
    };

    text_button(ui, value, value).clicked().then_some(package)
}

fn more(ui: &mut Ui, hidden: usize, all: &mut bool) {
    if hidden == 0 {
        return;
    }

    show_all(
        ui,
        ShowAll {
            text_id: "packages-more",
            name_id: "packages-more-name",
        },
        hidden,
        all,
    );
}

fn libraries(ui: &mut Ui, count: usize, all: &mut bool) {
    show_all(
        ui,
        ShowAll {
            text_id: "packages-libraries",
            name_id: "packages-libraries-name",
        },
        count,
        all,
    );
}

fn show_all(ui: &mut Ui, ShowAll { text_id, name_id }: ShowAll<'_>, count: usize, all: &mut bool) {
    let ctx = ui.ctx().clone();
    let text = i18n::text_with(&ctx, text_id, &[("count", Arg::from(count))]);
    let name = i18n::text_with(&ctx, name_id, &[("count", Arg::from(count))]);
    if text_button(ui, &text, &name).clicked() {
        *all = true;
    }
}

/// The heading `id`, with "None" under it for a `count` of zero. Returns
/// whether there are values to draw.
fn headed(ui: &mut Ui, id: &str, count: usize) -> bool {
    let title = i18n::text(ui.ctx(), id);
    let shown = (count > 0).then(|| count.to_string());
    minor_heading(ui, &title, shown.as_deref());
    if count > 0 {
        return true;
    }

    let tokens = tokens::current(ui.ctx());
    let text = i18n::text(ui.ctx(), "packages-value-none");
    ui.label(rich(ui, &text, Weight::Plain, BODY, tokens.secondary));
    false
}

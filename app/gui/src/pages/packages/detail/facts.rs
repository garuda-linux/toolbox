//! The left column of the detail page: the description and the facts of the
//! package. Every value is the database's own text, shown plain. Only a web
//! address opens, and only an `http` or `https` one.

use egui::{Context, Label, Ui};
use toolbox_core::features::packages::detail::web_address;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::{PropertyTexts, property_list, rich, wrapped_text_link};
use toolbox_plan::WebUrl;
use toolbox_state::packages::{InstallReason, PackageDetails};

use crate::i18n::Arg;
use crate::packages::Details;
use crate::pages::packages::row::repository;
use crate::pages::rows::Look;
use crate::{dates, i18n};

/// The facts of the shown details, keyed by them and the look.
pub type FactRows = RowCache<(Same<Details>, Look), Vec<Fact>>;

#[derive(Debug)]
pub struct Fact {
    pub label: String,
    pub value: Value,
}

impl Fact {
    pub fn new(ctx: &Context, id: &str, value: Value) -> Self {
        Self {
            label: i18n::text(ctx, id).into_owned(),
            value,
        }
    }
}

#[derive(Debug)]
pub enum Value {
    Plain(String),
    /// A version, which someone may paste into a bug report.
    Copied(String),
    /// An address and the text that links to it, arrow included.
    Web(WebUrl, String),
}

/// The description in full above the facts, as the list cuts it.
pub(super) fn description(ui: &mut Ui, text: &str) {
    if text.is_empty() {
        return;
    }

    ui.add(Label::new(rich(ui, text, Weight::Regular, BODY, ui.tokens().text)).wrap());
    ui.add_space(ui.tokens().sizes.card_gap);
}

pub(super) fn grid(ui: &mut Ui, facts: &[Fact]) {
    let ctx = ui.ctx().clone();
    let copy = |label: &str| {
        i18n::text_with(&ctx, "common-copy-value", &[("label", Arg::from(label))]).into_owned()
    };

    let copied = i18n::text(&ctx, "common-copied");

    let texts = PropertyTexts {
        copy: &copy,
        copied: &copied,
    };

    property_list(ui, Some(texts), |list| {
        for fact in facts {
            match &fact.value {
                Value::Plain(value) => list.row(&fact.label, value),
                Value::Copied(value) => list.row_copied(&fact.label, value),
                Value::Web(url, shown) => {
                    list.row_with(&fact.label, Some(url.as_str()), move |cell| {
                        let link =
                            wrapped_text_link(cell, shown, url.as_str(), cell.available_width());

                        if link.on_hover_text(url.as_str()).clicked() {
                            crate::links::open(cell.ctx(), url);
                        }
                    });
                }
            }
        }
    });
}

/// The rows of the grid. Lists that are empty and the installed rows of a
/// package that is not installed are left out.
pub fn facts(ctx: &Context, info: &PackageDetails) -> Vec<Fact> {
    let fact = |id: &str, value: Value| Fact::new(ctx, id, value);
    let mut facts = vec![fact(
        "packages-info-repository",
        Value::Plain(repository(ctx, &info.origin)),
    )];

    if let Some(own) = info
        .installed
        .as_ref()
        .filter(|own| own.version != info.version)
    {
        facts.push(fact(
            "packages-info-installed-version",
            Value::Copied(own.version.clone()),
        ));
    }

    facts.push(fact(
        "packages-info-size",
        Value::Plain(i18n::size(ctx, info.size)),
    ));

    let listed = |id: &str, joined: Option<String>| joined.map(|text| fact(id, Value::Plain(text)));

    facts.extend(listed("packages-info-licenses", joined(&info.licenses)));
    facts.extend(listed("packages-info-groups", joined(&info.groups)));

    facts.extend(installed(ctx, info));

    if let Some(url) = &info.url {
        facts.push(fact("packages-info-url", web(url, web_address)));
    }

    facts.extend(listed("packages-info-provides", joined(&info.provides)));
    facts.extend(listed("packages-info-conflicts", joined(&info.conflicts)));
    facts.extend(listed("packages-info-replaces", joined(&info.replaces)));
    facts
}

/// The values joined with commas, `None` for an empty list.
pub fn joined<T>(values: &[T]) -> Option<String>
where
    T: AsRef<str>,
{
    (!values.is_empty()).then(|| toolbox_text::joined(values))
}

/// An address opens only when it is a [`WebUrl`], else it shows as plain
/// text. `shown` gives the words of the link.
pub fn web(address: &str, shown: impl FnOnce(&WebUrl) -> &str) -> Value {
    WebUrl::new(address).map_or_else(
        |_no_link| Value::Plain(address.to_owned()),
        |url| {
            let words = format!("{} ↗", shown(&url));
            Value::Web(url, words)
        },
    )
}

pub fn installed(ctx: &Context, info: &PackageDetails) -> Vec<Fact> {
    let Some(own) = &info.installed else {
        return Vec::new();
    };

    let fact = |id: &str, value: String| Fact::new(ctx, id, Value::Plain(value));
    let reason = match own.reason {
        InstallReason::Explicit => "packages-reason-explicit",
        InstallReason::Dependency => "packages-reason-dependency",
    };

    own.date
        .map(|date| fact("packages-info-date", dates::day(ctx, date)))
        .into_iter()
        .chain([fact(
            "packages-info-reason",
            i18n::text(ctx, reason).into_owned(),
        )])
        .collect()
}

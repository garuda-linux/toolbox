//! The left column of the detail page: the description and the facts of the
//! package. Every value is the database's own text, shown plain. Only a web
//! address opens, and only an `http` or `https` one.

use egui::Context;
use toolbox_core::features::packages::detail::web_address;
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_state::packages::{InstallReason, PackageDetails};

use crate::packages::Details;
use crate::pages::details::{Fact, Value, web};
use crate::pages::packages::row::repository;
use crate::pages::rows::Look;
use crate::{dates, i18n};

/// The facts of the shown details, keyed by them and the look.
pub type FactRows = RowCache<(Same<Details>, Look), Vec<Fact>>;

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

//! The sentence of one queued change. `toolbox-core` names a change by a
//! code and its values in order. The Fluent message `change-<code>` takes
//! them as named arguments, so translators see what each one is.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use fluent_templates::{LanguageIdentifier, Loader as _};
use strum::VariantArray as _;
use toolbox_core::Summary;
use toolbox_core::features::{Why, protection_text_id};
use toolbox_plan::EntryId;

use super::{Arg, TEXTS, text_in, text_with_in};
use crate::catalogs::CatalogId;

pub fn sentence_in(language: &LanguageIdentifier, summary: &Summary) -> String {
    let title = summary
        .entry
        .as_ref()
        .and_then(|entry| entry_title(language, entry));

    let args: Vec<(&'static str, Arg<'_>)> = summary
        .code
        .argument_names()
        .iter()
        .copied()
        .zip(summary.values.iter())
        .map(|(name, value)| match (name, &title) {
            ("name", Some(title)) => (name, Arg::Text(title)),
            _ => (name, argument(name, value)),
        })
        .collect();

    text_with_in(
        language,
        &format!("change-{}", summary.code.as_str()),
        &args,
    )
    .into_owned()
}

/// Why a page's guard took a change out of the queue, in that page's words.
pub fn why_in(language: &LanguageIdentifier, why: &Why) -> Cow<'static, str> {
    let protection = why
        .protection
        .map(|kind| text_in(language, protection_text_id(kind)));

    let args = [
        Some(("name", Arg::Text(&why.name))),
        protection.as_deref().map(|text| ("why", Arg::Text(text))),
        why.variables
            .as_deref()
            .map(|variables| ("variables", Arg::Text(variables))),
    ];

    why.text.map_or_else(Cow::default, |id| {
        text_with_in(
            language,
            id,
            &args.into_iter().flatten().collect::<Vec<_>>(),
        )
    })
}

/// The title of a toggle catalog's entry, `None` when no catalog has it.
/// An id names one entry across the toggle catalogs.
fn entry_title(language: &LanguageIdentifier, entry: &EntryId) -> Option<String> {
    CatalogId::VARIANTS.iter().find_map(|catalog| {
        TEXTS.try_lookup(language, &format!("catalog-{}-{entry}", catalog.as_str()))
    })
}

fn argument<'a>(name: &str, value: &'a str) -> Arg<'a> {
    match (name, value.parse::<i64>()) {
        ("count", Ok(count)) => Arg::Count(count),
        _ => Arg::Text(value),
    }
}

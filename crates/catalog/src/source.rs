use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use toolbox_plan::EntryId;

use crate::{CatalogError, RuleError, SectionId};

/// A catalog file of titled sections, each with entries of the schema `E`.
///
/// The bounds are spelled out because serde would otherwise demand
/// `E: Default` for the defaulted lists, which no entry schema is.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "E: Deserialize<'de>"))]
pub struct RawCatalog<E> {
    #[serde(default)]
    pub section: Vec<RawSection<E>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "E: Deserialize<'de>"))]
pub struct RawSection<E> {
    pub id: String,
    pub title: String,
    pub icon: String,
    #[serde(default)]
    pub entry: Vec<E>,
}

pub fn read(dir: &Path, file: &str) -> Result<(String, String), CatalogError> {
    let path = dir.join(file);

    match toolbox_fs::read_regular(&path) {
        Ok(text) => Ok((text, path.display().to_string())),
        Err(error) => Err(CatalogError::Read {
            path,
            error: Arc::new(error),
        }),
    }
}

pub fn parse<T>(text: &str, source_name: &str) -> Result<T, CatalogError>
where
    T: serde::de::DeserializeOwned,
{
    toml::from_str(text).map_err(|error| CatalogError::Syntax {
        source_name: source_name.to_owned(),
        error,
    })
}

/// Whether `id` is lowercase words of ASCII letters and digits joined by
/// single dashes.
pub fn is_valid_id(id: &str) -> bool {
    id.split('-').all(|word| {
        !word.is_empty()
            && word
                .chars()
                .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit())
    })
}

/// Claims `id` for one section or entry of a file. Sections and entries
/// share one namespace per file, so an id names one thing in self-tests
/// and translations.
pub fn claim_id(id: &str, seen: &mut BTreeSet<String>) -> Result<EntryId, RuleError> {
    if !is_valid_id(id) {
        return Err(RuleError::BadId);
    }

    claim_unique(id, seen)?;
    EntryId::new(id).map_err(|_overlong| RuleError::BadId)
}

fn claim_unique(id: &str, seen: &mut BTreeSet<String>) -> Result<(), RuleError> {
    if !seen.insert(id.to_owned()) {
        return Err(RuleError::DuplicateId);
    }

    Ok(())
}

pub fn claim_section(
    id: &SectionId,
    title: &str,
    icon: &str,
    entries: usize,
    seen: &mut BTreeSet<String>,
) -> Result<(), RuleError> {
    claim_unique(id.as_str(), seen)?;

    if is_blank(title) {
        return Err(RuleError::EmptyTitle);
    }

    hides_nothing(title)?;

    if is_blank(icon) {
        return Err(RuleError::EmptyIcon);
    }

    if entries == 0 {
        return Err(RuleError::NoEntries);
    }

    Ok(())
}

pub fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// A text may run over lines, nothing else hidden passes.
pub fn hides_nothing(text: &str) -> Result<(), RuleError> {
    if text
        .chars()
        .any(|ch| ch != '\n' && toolbox_text::is_hidden(ch))
    {
        return Err(RuleError::HiddenCharacter(text.to_owned()));
    }

    Ok(())
}

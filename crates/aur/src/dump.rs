//! The metadata dump: a gzipped JSON array of every package. Read as a
//! stream, and each entry is cleaned the moment it is read, so only the
//! trimmed packages stay in memory, never the whole dump.

#[cfg(test)]
pub mod tests;

use core::cell::Cell;
use std::collections::BTreeMap;
use std::fmt;
use std::io::{BufReader, Read};
use std::sync::Arc;

use flate2::read::MultiGzDecoder;
use jiff::Timestamp;
use serde::Deserialize;
use serde::de::{Deserializer as _, Error as _, SeqAccess, Visitor};
use toolbox_plan::PackageName;
use toolbox_state::aur::AurPackage;
use toolbox_text::plain_up_to;

use crate::clean::{DESCRIPTION_CHARS, MAINTAINER_CHARS, URL_CHARS, VERSION_CHARS, list, optional};

/// The AUR holds about 100k packages. Far more is no dump of it.
const MAX_ENTRIES: usize = 400_000;

/// Packages by name, each name once, the first copy kept as pacman
/// would take it.
type Packages = BTreeMap<PackageName, AurPackage>;

#[derive(Clone, Debug, thiserror::Error)]
pub enum DumpError {
    #[error("the package list is larger than {0} bytes unpacked")]
    TooLarge(u64),
    #[error("the package list holds more than {0} packages")]
    TooMany(usize),
    /// The stream broke off or is not gzipped.
    #[error("the package list could not be read: {0}")]
    Unreadable(Arc<serde_json::Error>),
    /// Shared so the problem stays `Clone`. The message holds its words,
    /// so it is no source.
    #[error("the package list is not understood: {0}")]
    Malformed(Arc<serde_json::Error>),
}

/// The fields of one entry the app keeps. Every other field is skipped
/// while it is read. Missing and `null` read as empty.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Raw {
    name: Option<String>,
    version: Option<String>,
    description: Option<String>,
    #[serde(rename = "URL")]
    url: Option<String>,
    num_votes: Option<u64>,
    popularity: Option<f64>,
    out_of_date: Option<i64>,
    maintainer: Option<String>,
    first_submitted: Option<i64>,
    last_modified: Option<i64>,
    depends: Option<Vec<String>>,
    make_depends: Option<Vec<String>>,
    opt_depends: Option<Vec<String>>,
    provides: Option<Vec<String>>,
    conflicts: Option<Vec<String>>,
    license: Option<Vec<String>>,
    keywords: Option<Vec<String>>,
}

struct PackagesVisitor<'a> {
    max_entries: usize,
    /// The JSON reader wraps the text of the error, so only this flag tells
    /// the case apart.
    too_many: &'a Cell<bool>,
}

impl<'de> Visitor<'de> for PackagesVisitor<'_> {
    type Value = Packages;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an array of AUR packages")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Packages, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut packages = Packages::new();

        while let Some(raw) = seq.next_element::<Raw>()? {
            let Some(package) = cleaned(raw) else {
                continue;
            };

            if packages.contains_key(&package.name) {
                continue;
            }

            if packages.len() == self.max_entries {
                self.too_many.set(true);
                return Err(A::Error::custom("the package list holds too many packages"));
            }

            packages.insert(package.name.clone(), package);
        }

        Ok(packages)
    }
}

/// # Errors
///
/// [`DumpError`] when the stream cannot be read, is no gzipped JSON array of
/// packages, unpacks to more than `max_bytes` or holds too many packages.
pub fn parse(gzipped: impl Read, max_bytes: u64) -> Result<Vec<AurPackage>, DumpError> {
    parse_capped(gzipped, max_bytes, MAX_ENTRIES)
}

fn parse_capped(
    gzipped: impl Read,
    max_bytes: u64,
    max_entries: usize,
) -> Result<Vec<AurPackage>, DumpError> {
    // One byte over the limit tells a dump of exactly the limit from a
    // larger one.
    let mut unpacked = MultiGzDecoder::new(gzipped).take(max_bytes.saturating_add(1));
    let too_many = Cell::new(false);
    let mut reader = serde_json::Deserializer::from_reader(BufReader::new(&mut unpacked));
    let read = reader.deserialize_seq(PackagesVisitor {
        max_entries,
        too_many: &too_many,
    });

    if unpacked.limit() == 0 {
        return Err(DumpError::TooLarge(max_bytes));
    }

    match read {
        Ok(packages) => Ok(packages.into_values().collect()),
        Err(_) if too_many.get() => Err(DumpError::TooMany(max_entries)),
        Err(error) if error.is_io() => Err(DumpError::Unreadable(Arc::new(error))),
        Err(error) => Err(DumpError::Malformed(Arc::new(error))),
    }
}

fn cleaned(raw: Raw) -> Option<AurPackage> {
    let name = PackageName::new(raw.name?).ok()?;
    let texts = |values: Option<Vec<String>>| list(&values.unwrap_or_default());

    Some(AurPackage {
        name,
        version: plain_up_to(raw.version.as_deref().unwrap_or_default(), VERSION_CHARS),
        description: plain_up_to(
            raw.description.as_deref().unwrap_or_default(),
            DESCRIPTION_CHARS,
        ),
        url: optional(raw.url.as_deref(), URL_CHARS),
        votes: raw
            .num_votes
            .map_or(0, |votes| u32::try_from(votes).unwrap_or(u32::MAX)),
        popularity: raw
            .popularity
            .filter(|popularity| popularity.is_finite() && *popularity >= 0.0_f64)
            .unwrap_or_default(),
        out_of_date: moment(raw.out_of_date),
        maintainer: optional(raw.maintainer.as_deref(), MAINTAINER_CHARS),
        first_submitted: moment(raw.first_submitted),
        last_modified: moment(raw.last_modified),
        depends: texts(raw.depends),
        make_depends: texts(raw.make_depends),
        opt_depends: texts(raw.opt_depends),
        provides: texts(raw.provides),
        conflicts: texts(raw.conflicts),
        licenses: texts(raw.license),
        keywords: texts(raw.keywords),
    })
}

/// `None` for a date the AUR leaves out or one beyond the calendar.
fn moment(seconds: Option<i64>) -> Option<Timestamp> {
    Timestamp::from_second(seconds?).ok()
}

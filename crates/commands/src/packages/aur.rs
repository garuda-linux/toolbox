//! `packages search --aur`, `show --aur` and `install --aur`: the AUR's
//! copy of its daily dump, searched in the page's order, one package's
//! facts, and builds through paru as the page queues them.

mod install;

pub use install::{filled, old_path_note, queue_install, warn_old_path};
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::Serialize;
use toolbox_aur::{AurError, AurSource, moment};
use toolbox_cli::output::{Mark, Paint, Row};
use toolbox_core::ChangeSet;
use toolbox_core::features::packages::aur::{AurCatalog, row_state, toggle};
use toolbox_plan::{PackageName, Toggle};
use toolbox_services::aur_page::package_page;
use toolbox_state::Snapshot;
use toolbox_state::aur::AurPackage;
use toolbox_state::packages::Installed;
use toolbox_text::OutsideText;

use super::super::change::Refused;
use super::super::out::{Listing, facts_text, joined_or_none};
use super::rows::{InstalledRow, OptionalRow, depends_text, with_optional};
use super::wish::package_refused;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AurRow {
    #[serde(rename = "id")]
    pub name: PackageName,
    pub description: OutsideText,
    pub version: OutsideText,
    pub votes: u32,
    pub popularity: f64,
    #[serde(with = "jiff::fmt::serde::timestamp::second::optional")]
    pub out_of_date: Option<Timestamp>,
    pub installed: Option<InstalledRow>,
}

/// One AUR package as `packages show --aur` prints it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AurInfo {
    #[serde(rename = "id")]
    pub name: PackageName,
    pub version: OutsideText,
    pub description: OutsideText,
    pub url: Option<OutsideText>,
    pub votes: u32,
    pub popularity: f64,
    #[serde(with = "jiff::fmt::serde::timestamp::second::optional")]
    pub out_of_date: Option<Timestamp>,
    pub maintainer: Option<OutsideText>,
    #[serde(with = "jiff::fmt::serde::timestamp::second::optional")]
    pub first_submitted: Option<Timestamp>,
    #[serde(with = "jiff::fmt::serde::timestamp::second::optional")]
    pub last_modified: Option<Timestamp>,
    pub depends: Vec<OutsideText>,
    pub make_depends: Vec<OutsideText>,
    pub optional: Vec<OptionalRow>,
    pub provides: Vec<OutsideText>,
    pub conflicts: Vec<OutsideText>,
    pub licenses: Vec<OutsideText>,
    pub keywords: Vec<OutsideText>,
    pub aur_page: String,
    pub installed: Option<InstalledRow>,
}

impl AurRow {
    fn of(package: &AurPackage, installed: &BTreeMap<PackageName, Installed>) -> Self {
        Self {
            name: package.name.clone(),
            description: package.description.clone(),
            version: package.version.clone(),
            votes: package.votes,
            popularity: package.popularity,
            out_of_date: package.out_of_date,
            installed: installed_row(&package.name, installed),
        }
    }
}

impl AurInfo {
    fn of(package: AurPackage, installed: &BTreeMap<PackageName, Installed>) -> Self {
        Self {
            aur_page: package_page(&package.name),
            installed: installed_row(&package.name, installed),
            optional: package.optional().map(OptionalRow::from).collect(),
            name: package.name.clone(),
            version: package.version,
            description: package.description,
            url: package.url,
            votes: package.votes,
            popularity: package.popularity,
            out_of_date: package.out_of_date,
            maintainer: package.maintainer,
            first_submitted: package.first_submitted,
            last_modified: package.last_modified,
            depends: package.depends,
            make_depends: package.make_depends,
            provides: package.provides,
            conflicts: package.conflicts,
            licenses: package.licenses,
            keywords: package.keywords,
        }
    }
}

fn installed_row(
    package: &PackageName,
    installed: &BTreeMap<PackageName, Installed>,
) -> Option<InstalledRow> {
    installed.get(package).cloned().map(InstalledRow::from)
}

/// The AUR packages `text` matches, the exact name first, then names that
/// start with it, then the rest, each part the most popular first.
///
/// # Errors
///
/// [`AurError`] when there is no copy of the AUR.
pub fn found(
    text: Option<&str>,
    aur: &dyn AurSource,
    installed: &BTreeMap<PackageName, Installed>,
) -> Result<Vec<AurRow>, AurError> {
    let catalog = AurCatalog::new(aur.index()?);
    let entries = catalog.entries();

    Ok(catalog
        .view(text.unwrap_or_default())
        .into_iter()
        .filter_map(|place| entries.get(place))
        .map(|package| AurRow::of(package, installed))
        .collect())
}

/// One AUR package, `None` when the AUR has none of that name.
///
/// # Errors
///
/// [`AurError`] when there is no copy of the AUR.
pub(super) fn aur_info(
    package: &PackageName,
    aur: &dyn AurSource,
    installed: &BTreeMap<PackageName, Installed>,
) -> Result<Option<AurInfo>, AurError> {
    let index = aur.index()?;

    Ok(index
        .packages
        .into_iter()
        .find(|entry| entry.name == *package)
        .map(|entry| AurInfo::of(entry, installed)))
}

/// A paru build of every package of `packages`, as the page queues it.
///
/// # Errors
///
/// [`Refused`] without a copy of the AUR, for a name the AUR does not
/// have, when every package is installed already and stays, or a system whose
/// packages could not be read. An installed package among others is left
/// out.
pub fn install_onto(
    packages: &[PackageName],
    aur: &dyn AurSource,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let catalog = AurCatalog::new(
        aur.index()
            .map_err(|error| Refused::Unavailable(error.to_string()))?,
    );

    let snapshot = &with_names(snapshot, &catalog);

    // Every name is checked before the first is queued, so a refused
    // command leaves no part of itself behind.
    for package in packages {
        if catalog.entry(package).is_none() {
            let known = catalog.entries().iter().map(|entry| entry.name.as_str());
            return Err(Refused::Unknown(format!(
                "`{package}` is not in the AUR, see `packages search --aur`"
            ))
            .hinted(package.as_str(), known));
        }
    }

    let (installed, open): (Vec<&PackageName>, Vec<&PackageName>) =
        packages.iter().partition(|package| {
            let row = row_state(package, snapshot, changes);
            row.installed && row.queued != Some(Toggle::Off)
        });

    if let Some(first) = installed.first()
        && open.is_empty()
    {
        return Err(Refused::nothing(format_args!("`{first}` is installed")));
    }

    for package in open {
        toggle(package, Toggle::On, snapshot, changes)
            .map_err(|refused| package_refused(package, &refused, snapshot))?;
    }

    Ok(())
}

/// The snapshot with the AUR's names of `catalog`, which the split path
/// checks conflicts against.
fn with_names(snapshot: &Snapshot, catalog: &AurCatalog) -> Snapshot {
    let mut snapshot = snapshot.clone();

    snapshot.insert(catalog.names());
    snapshot
}

/// The AUR packages, on when installed, with the command that shows one.
pub fn aur_listing(rows: &[AurRow]) -> Listing<'_> {
    let installed = rows.iter().filter(|row| row.installed.is_some()).count();

    Listing {
        title: "AUR packages",
        summary: Some(format!("{}, {installed} installed", rows.len())),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                let mark = if row.installed.is_some() {
                    Mark::On
                } else {
                    Mark::Off
                };

                let votes = format!("{} votes", row.votes);
                let flagged = if row.out_of_date.is_some() {
                    "out of date"
                } else {
                    ""
                };

                let cells = [
                    Cow::from(row.name.as_str()),
                    Cow::from(row.version.as_str()),
                    Cow::from(votes),
                    Cow::from(flagged),
                    Cow::from(row.description.as_str()),
                ];

                Row::new(mark, cells)
            })
            .collect(),
        hint: (!rows.is_empty()).then_some(Cow::Borrowed(
            "garuda-toolbox packages show --aur <package>",
        )),
    }
}

/// The facts of one AUR package, the lists joined by commas.
pub fn aur_info_text(paint: Paint, info: &AurInfo) -> String {
    let none = || "none".to_owned();
    let facts: Vec<(&str, String)> = vec![
        ("description", info.description.to_string()),
        ("version", info.version.to_string()),
        (
            "installed",
            info.installed.as_ref().map_or_else(
                || "no".to_owned(),
                |installed| format!("{} ({})", installed.version, <&str>::from(installed.reason)),
            ),
        ),
        (
            "maintainer",
            info.maintainer
                .as_ref()
                .map_or_else(none, ToString::to_string),
        ),
        ("votes", info.votes.to_string()),
        ("popularity", format!("{:.2}", info.popularity)),
        (
            "first submitted",
            info.first_submitted.map_or_else(none, day),
        ),
        ("last updated", info.last_modified.map_or_else(none, day)),
        (
            "out of date",
            info.out_of_date.map_or_else(|| "no".to_owned(), day),
        ),
        ("licenses", joined_or_none(&info.licenses)),
        (
            "website",
            info.url.as_ref().map_or_else(none, ToString::to_string),
        ),
        ("aur page", info.aur_page.clone()),
        ("depends on", depends_text(&info.depends)),
        ("make dependencies", joined_or_none(&info.make_depends)),
        ("provides", joined_or_none(&info.provides)),
        ("conflicts with", joined_or_none(&info.conflicts)),
        ("keywords", joined_or_none(&info.keywords)),
    ];

    facts_text(
        paint,
        info.name.as_str(),
        &with_optional(facts, &info.optional),
    )
}

/// Why there is no copy yet, with the time of the next allowed download.
pub(super) fn waiting_text(next: Timestamp) -> String {
    format!(
        "the AUR's package list could not be downloaded, the next try is on {} (UTC)",
        moment(next)
    )
}

/// `2025-01-10`, in UTC.
fn day(time: Timestamp) -> String {
    time.strftime("%Y-%m-%d").to_string()
}

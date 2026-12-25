//! What `packages search` and `packages show` print: a row per package,
//! and one package's facts. JSON keeps sizes in bytes and dates in
//! seconds, the text shows them as people read them.

use std::borrow::Cow;

use serde::Serialize;
use toolbox_cli::output::{Mark, Paint, Row};
use toolbox_core::features::packages::detail::by_kind;
use toolbox_plan::PackageName;
use toolbox_state::packages::{
    IndexEntry, InstallReason, Installed, OptionalDependency, Origin, PackageDetails,
};
use toolbox_text::{OutsideText, size};

use super::super::out::{Listing, facts_text, joined_or_none};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PackageRow {
    #[serde(rename = "id")]
    pub name: PackageName,
    pub description: OutsideText,
    /// The repository's version, the installed one for a foreign package.
    pub version: String,
    /// `None` for a package no configured repository that was read offers.
    pub repository: Option<String>,
    /// Bytes once installed.
    pub size: u64,
    pub installed: Option<InstalledRow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InstalledRow {
    pub version: String,
    pub reason: InstallReason,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PackageInfo {
    #[serde(rename = "id")]
    pub name: PackageName,
    pub description: OutsideText,
    pub version: String,
    pub repository: Option<String>,
    pub size: u64,
    pub url: Option<OutsideText>,
    pub licenses: Vec<OutsideText>,
    pub groups: Vec<OutsideText>,
    pub depends: Vec<String>,
    pub optional: Vec<OptionalRow>,
    pub required_by: Vec<OutsideText>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub replaces: Vec<String>,
    pub installed: Option<InstalledInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OptionalRow {
    #[serde(rename = "id")]
    pub name: PackageName,
    /// `null` for a dependency its package gives no reason for.
    pub reason: Option<OutsideText>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InstalledInfo {
    pub version: String,
    pub reason: InstallReason,
    #[serde(with = "jiff::fmt::serde::timestamp::second::optional")]
    pub date: Option<jiff::Timestamp>,
    pub files: Vec<OutsideText>,
}

impl PackageRow {
    pub fn of(entry: &IndexEntry) -> Self {
        Self {
            name: entry.name.clone(),
            description: entry.description.clone(),
            version: entry.version.clone(),
            repository: repository(&entry.origin),
            size: entry.size,
            installed: entry.installed.clone().map(InstalledRow::from),
        }
    }
}

impl From<Installed> for InstalledRow {
    fn from(installed: Installed) -> Self {
        Self {
            version: installed.version,
            reason: installed.reason,
        }
    }
}

impl From<OptionalDependency> for OptionalRow {
    fn from(OptionalDependency { name, reason }: OptionalDependency) -> Self {
        Self {
            name,
            reason: Some(reason).filter(|reason| !reason.is_empty()),
        }
    }
}

impl PackageInfo {
    pub fn of(details: PackageDetails) -> Self {
        Self {
            name: details.name,
            description: details.description,
            version: details.version,
            repository: repository(&details.origin),
            size: details.size,
            url: details.url,
            licenses: details.licenses,
            groups: details.groups,
            depends: details.depends,
            optional: details
                .optional
                .into_iter()
                .map(OptionalRow::from)
                .collect(),
            required_by: details.required_by,
            provides: details.provides,
            conflicts: details.conflicts,
            replaces: details.replaces,
            installed: details.installed.map(|installed| InstalledInfo {
                version: installed.version,
                reason: installed.reason,
                date: installed.date,
                files: installed.files,
            }),
        }
    }
}

/// The packages, on when installed, with the command that shows one.
pub fn listing(rows: &[PackageRow]) -> Listing<'_> {
    let installed = rows.iter().filter(|row| row.installed.is_some()).count();

    Listing {
        title: "Packages",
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

                let version: Cow<'_, str> = match &row.installed {
                    Some(own) if own.version != row.version => {
                        Cow::Owned(format!("{} -> {}", own.version, row.version))
                    }
                    Some(_) | None => Cow::Borrowed(&row.version),
                };

                let cells = [
                    Cow::Borrowed(row.name.as_str()),
                    version,
                    Cow::Borrowed(row.repository.as_deref().unwrap_or("no repository")),
                    Cow::Borrowed(&row.description),
                ];

                Row::new(mark, cells)
            })
            .collect(),
        hint: (!rows.is_empty()).then_some(Cow::Borrowed("garuda-toolbox packages show <package>")),
    }
}

/// `name: what it adds` for each, joined by commas.
fn optional_text(dependency: &OptionalRow) -> String {
    let name = &dependency.name;

    dependency
        .reason
        .as_ref()
        .map_or_else(|| name.to_string(), |reason| format!("{name}: {reason}"))
}

/// The facts of one package, the lists joined by commas.
pub fn info_text(paint: Paint, info: &PackageInfo) -> String {
    let installed = info.installed.as_ref();
    let facts: Vec<(&str, String)> = vec![
        ("description", info.description.to_string()),
        (
            "repository",
            info.repository.clone().unwrap_or_else(|| "none".to_owned()),
        ),
        ("version", info.version.clone()),
        (
            "installed",
            installed.map_or_else(
                || "no".to_owned(),
                |installed| format!("{} ({})", installed.version, <&str>::from(installed.reason)),
            ),
        ),
        ("size", size(info.size)),
        (
            "website",
            info.url
                .as_ref()
                .map_or_else(|| "none".to_owned(), ToString::to_string),
        ),
        ("licenses", joined_or_none(&info.licenses)),
        ("groups", joined_or_none(&info.groups)),
        ("depends on", depends_text(&info.depends)),
        ("required by", joined_or_none(&info.required_by)),
        ("provides", joined_or_none(&info.provides)),
        ("conflicts with", joined_or_none(&info.conflicts)),
        ("replaces", joined_or_none(&info.replaces)),
        (
            "files",
            installed.map_or_else(
                || "none".to_owned(),
                |installed| installed.files.len().to_string(),
            ),
        ),
    ];

    facts_text(
        paint,
        info.name.as_str(),
        &with_optional(facts, &info.optional),
    )
}

/// The packages by name and only a count of the libraries, which pacman
/// lists beside the packages that hold them. `--json` has them all.
pub(super) fn depends_text<T>(depends: &[T]) -> String
where
    T: AsRef<str>,
{
    let parts = by_kind(depends);
    let libraries = match parts.libraries.len() {
        0 => return joined_or_none(&parts.packages),
        1 => "1 library".to_owned(),
        count => format!("{count} libraries"),
    };

    if parts.packages.is_empty() {
        libraries
    } else {
        format!("{} and {libraries}", parts.packages.join(", "))
    }
}

/// `facts` with a line for each optional dependency at the end, as their
/// reasons do not read well in one line.
pub(super) fn with_optional<'a>(
    mut facts: Vec<(&'a str, String)>,
    optional: &[OptionalRow],
) -> Vec<(&'a str, String)> {
    let names = core::iter::once("optional").chain(core::iter::repeat(""));
    if optional.is_empty() {
        facts.push(("optional", "none".to_owned()));
    }

    facts.extend(names.zip(optional.iter().map(optional_text)));
    facts
}

fn repository(origin: &Origin) -> Option<String> {
    match origin {
        Origin::Repository(repo) => Some(repo.clone()),
        Origin::Foreign | Origin::Unread => None,
    }
}

//! Entry fields beside the check: the packages and units that come along
//! with an entry's package, its desktops, its picture, its glyph and its
//! website.

use serde::Deserialize;
use toolbox_plan::{PackageName, UnitName, WebUrl};

use super::Check;
use crate::{RuleError, source};

/// One more thing changed together with the entry: a package installed
/// with it, or a unit enabled once the packages are there.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(super) enum RawAlso {
    Package(String),
    Service(String),
    UserService(String),
}

/// None of it decides the shown state, the check does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Also {
    pub packages: Vec<PackageName>,
    pub units: Vec<UnitName>,
    pub user_units: Vec<UnitName>,
}

pub fn also(raw: Option<Vec<RawAlso>>, check: &Check) -> Result<Also, RuleError> {
    let Some(raw) = raw else {
        return Ok(Also::default());
    };

    let Check::Package(main) = check else {
        return Err(RuleError::AlsoWithoutPackage);
    };

    if raw.is_empty() {
        return Err(RuleError::EmptyAlso);
    }

    let mut also = Also::default();

    for extra in raw {
        match extra {
            RawAlso::Package(name) => {
                let package = PackageName::new(name)?;

                if package == *main || also.packages.contains(&package) {
                    return Err(RuleError::AlsoRepeats(package.to_string()));
                }

                also.packages.push(package);
            }
            RawAlso::Service(name) => push_unit(&mut also.units, name, RuleError::AlsoRepeats)?,
            RawAlso::UserService(name) => {
                push_unit(&mut also.user_units, name, RuleError::AlsoRepeats)?;
            }
        }
    }

    Ok(also)
}

pub(super) fn push_unit(
    units: &mut Vec<UnitName>,
    name: String,
    twice: fn(String) -> RuleError,
) -> Result<(), RuleError> {
    let unit = UnitName::new(name)?;

    if units.contains(&unit) {
        return Err(twice(unit.to_string()));
    }

    units.push(unit);
    Ok(())
}

/// `XDG_CURRENT_DESKTOP` names. An empty list in the file would hide the
/// entry everywhere, so it is refused rather than read as "any".
pub(super) fn desktops(names: Option<Vec<String>>) -> Result<Vec<String>, RuleError> {
    let Some(names) = names else {
        return Ok(Vec::new());
    };

    if names.is_empty() || names.iter().any(|name| source::is_blank(name)) {
        return Err(RuleError::EmptyDesktop);
    }

    Ok(names)
}

/// A file name in the catalog's icon folder. Plain names only, so an entry
/// can never point the app at another file.
pub fn icon(name: Option<String>) -> Result<Option<String>, RuleError> {
    let Some(name) = name else {
        return Ok(None);
    };

    let plain = !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '.' | '_' | '-'));

    if plain {
        Ok(Some(name))
    } else {
        Err(RuleError::BadIcon(name))
    }
}

/// A freedesktop name, as a section's `icon`. The app draws only the glyphs
/// it bundles under such a name, so a file or a path never reaches it.
pub fn glyph(name: Option<String>) -> Result<Option<String>, RuleError> {
    let Some(name) = name else {
        return Ok(None);
    };

    let edges = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit();
    let freedesktop = name.starts_with(edges)
        && name.ends_with(edges)
        && name.chars().all(|letter| edges(letter) || letter == '-');

    if freedesktop {
        Ok(Some(name))
    } else {
        Err(RuleError::BadGlyph(name))
    }
}

/// Stricter than a [`WebUrl`]: only `https`, and a host in ASCII.
pub fn url(link: Option<String>) -> Result<Option<WebUrl>, RuleError> {
    link.map(|link| entry_url(&link).ok_or(RuleError::BadUrl(link)))
        .transpose()
}

pub fn entry_url(link: &str) -> Option<WebUrl> {
    WebUrl::new(link).ok().filter(|url| {
        url.as_str()
            .strip_prefix("https://")
            .and_then(|rest| rest.split(['/', '?', '#']).next())
            .is_some_and(is_host)
    })
}

/// ASCII only, so a look-alike letter of another script or a fullwidth
/// digit cannot pass for the host or port it imitates.
fn is_host(authority: &str) -> bool {
    let (host, port) = authority.split_once(':').unwrap_or((authority, ""));

    let labels_ok = host.split('.').all(|label| {
        label.starts_with(|letter: char| letter.is_ascii_alphanumeric())
            && label
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || letter == '-')
    });

    labels_ok && is_port(port)
}

fn is_port(port: &str) -> bool {
    port.is_empty()
        || (port.len() <= 5
            && port.chars().all(|digit| digit.is_ascii_digit())
            && port.parse::<u16>().is_ok())
}

//! How each list reads as text: the mark of every row, the summary in the
//! title's brackets and the next step under it.

#[cfg(test)]
mod tests;

use core::fmt::Write as _;
use std::borrow::Cow;

use toolbox_cli::output::{Mark, Row};
use toolbox_plan::{Toggle, UnitName, UnitScope, UserName};
use toolbox_state::services::{ActiveState, UnitMask};
use toolbox_text::checked_text;

use super::{GroupRow, KernelRow, LocaleRow, ServiceRow, ToggleRow, UserRow};
use crate::change::{Refused, started};
use crate::out::{Listing, quoted};

pub const SWITCHES: ToggleKind = ToggleKind {
    title: "Switches",
    on: "on",
    hint: "garuda-toolbox toggle on <id>",
};

pub const SETUP: ToggleKind = ToggleKind {
    title: "Setup Assistant",
    on: "on",
    hint: "garuda-toolbox setup apply <id>...",
};

pub const APPS: ToggleKind = ToggleKind {
    title: "Apps",
    on: "installed",
    hint: "garuda-toolbox apps install <id>",
};

/// How a list of switches or apps names itself, what it counts as on and
/// the command it hints at.
pub struct ToggleKind {
    pub title: &'static str,
    pub on: &'static str,
    pub hint: &'static str,
}

pub fn services<'a>(rows: &[&'a ServiceRow], scope: UnitScope) -> Listing<'a> {
    let running = count(rows, |row| row.active == ActiveState::Active);
    let failed = count(rows, |row| row.active == ActiveState::Failed);
    let mut summary = format!("{}, {running} running", rows.len());
    if failed > 0 {
        write!(summary, ", {failed} failed").ok();
    }

    let user = match scope {
        UnitScope::User => " --user",
        UnitScope::System => "",
    };

    let all_masked = !rows.is_empty() && rows.iter().all(|row| row.file_state.mask().is_on());
    let unmasks = |row: &&ServiceRow| row.file_state.mask() == UnitMask::Lasting;
    let verb = if !all_masked {
        "start"
    } else if rows.iter().any(unmasks) {
        "unmask"
    } else {
        "show"
    };

    Listing {
        title: "Services",
        summary: Some(summary),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                let (mark, state) = match row.active {
                    ActiveState::Active => (Mark::On, "running"),
                    ActiveState::Inactive => (Mark::Off, "stopped"),
                    ActiveState::Failed => (Mark::Problem, "failed"),
                    other @ (ActiveState::Reloading
                    | ActiveState::Activating
                    | ActiveState::Deactivating
                    | ActiveState::Maintenance
                    | ActiveState::Refreshing
                    | ActiveState::Other) => (Mark::Blank, other.into_str()),
                };

                let boot = match row.file_state.mask() {
                    UnitMask::Runtime => "masked at runtime",
                    UnitMask::Off | UnitMask::Lasting if row.at_boot => started(scope),
                    UnitMask::Off | UnitMask::Lasting => "",
                };

                Row::new(
                    mark,
                    [unescaped(row.name.as_str()), state.into(), boot.into()],
                )
            })
            .collect(),
        hint: Some(Cow::Owned(format!(
            "garuda-toolbox services {verb}{user} <name>"
        ))),
    }
}

/// Switches and apps alike: the id to type first, then the title.
pub fn toggles<'a>(rows: &[&'a ToggleRow], kind: &ToggleKind) -> Listing<'a> {
    let on = count(rows, |row| row.state == Some(Toggle::On));
    let unknown = count(rows, |row| row.state.is_none());
    let mut summary = format!("{}, {on} {}", rows.len(), kind.on);
    if unknown > 0 {
        write!(summary, ", {unknown} unknown").ok();
    }

    Listing {
        title: kind.title,
        summary: Some(summary),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                let mark = match row.state {
                    Some(Toggle::On) => Mark::On,
                    Some(Toggle::Off) => Mark::Off,
                    None => Mark::Unknown,
                };

                Row::new(mark, [row.id.as_str(), row.label(), &row.name])
            })
            .collect(),
        hint: Some(Cow::Borrowed(kind.hint)),
    }
}

pub fn kernels<'a>(rows: &[&'a KernelRow]) -> Listing<'a> {
    let installed = count(rows, |row| row.installed);
    let running = count(rows, |row| row.running);

    Listing {
        title: "Kernels",
        summary: Some(format!(
            "{}, {installed} installed, {running} running",
            rows.len()
        )),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                let (mark, state) = if row.running {
                    (Mark::On, "running")
                } else if row.installed {
                    (Mark::On, "installed")
                } else {
                    (Mark::Off, "")
                };

                let default = if row.default == Some(true) {
                    "default"
                } else {
                    ""
                };

                Row::new(mark, [row.name.as_str(), &row.version, state, default])
            })
            .collect(),
        hint: Some(Cow::Borrowed("garuda-toolbox kernels install <name>")),
    }
}

pub fn locales<'a>(rows: &[&'a LocaleRow]) -> Listing<'a> {
    let enabled = count(rows, |row| row.enabled);

    Listing {
        title: "Locales",
        summary: Some(format!("{}, {enabled} enabled", rows.len())),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                let (mark, state) = match (row.enabled, row.system) {
                    (_, true) => (Mark::On, "system"),
                    (true, false) => (Mark::On, "enabled"),
                    (false, false) => (Mark::Off, ""),
                };

                Row::new(mark, [row.locale.as_str(), &row.charset, state])
            })
            .collect(),
        hint: Some(Cow::Borrowed("garuda-toolbox locales enable <locale>")),
    }
}

/// `hidden` is how many system accounts the filter left out.
pub fn users<'a>(rows: &[&'a UserRow], hidden: usize) -> Listing<'a> {
    let (summary, hint) = if hidden == 0 {
        (
            rows.len().to_string(),
            Some(Cow::Borrowed("garuda-toolbox users edit <user>")),
        )
    } else {
        (
            format!("{}, {hidden} system accounts hidden", rows.len()),
            Some(Cow::Borrowed("add --all to see them")),
        )
    };

    Listing {
        title: "Users",
        summary: Some(summary),
        head: &["USER", "NAME", "SHELL"],
        rows: rows
            .iter()
            .map(|row| {
                Row::new(
                    Mark::Blank,
                    [
                        row.name.as_str(),
                        row.full_name.as_deref().unwrap_or_default(),
                        checked_text(&row.shell),
                    ],
                )
            })
            .collect(),
        hint,
    }
}

pub fn groups<'a>(rows: &[&'a GroupRow]) -> Listing<'a> {
    Listing {
        title: "Groups",
        summary: Some(rows.len().to_string()),
        head: &["GROUP", "MEMBERS"],
        rows: rows
            .iter()
            .map(|row| {
                let members: Vec<&str> = row.members.iter().map(UserName::as_str).collect();
                Row::plain([Cow::from(row.name.as_str()), Cow::from(members.join(", "))])
            })
            .collect(),
        hint: Some(Cow::Borrowed("garuda-toolbox groups add <group>")),
    }
}

fn count<T>(rows: &[T], wanted: impl Fn(&T) -> bool) -> usize {
    rows.iter().filter(|row| wanted(row)).count()
}

/// The unit of `known` that `typed` names: its own name, else the one the
/// text shows [`unescaped`]. An unknown name stays as typed.
///
/// # Errors
///
/// [`Refused::Unknown`] when no unit has the name and several read as it
/// once unescaped, naming them as systemd writes them.
pub fn typed_unit<'a>(
    typed: &'a UnitName,
    known: impl IntoIterator<Item = &'a UnitName> + Clone,
) -> Result<&'a UnitName, Refused> {
    if let Some(exact) = known.clone().into_iter().find(|unit| *unit == typed) {
        return Ok(exact);
    }

    let alike: Vec<&UnitName> = known
        .into_iter()
        .filter(|unit| unescaped(unit.as_str()) == typed.as_str())
        .collect();

    match alike.as_slice() {
        [] => Ok(typed),
        [unit] => Ok(unit),
        several => Err(Refused::Unknown(format!(
            "`{typed}` names {} units: {}\ntype one of them as it is written here",
            several.len(),
            quoted(several)
        ))),
    }
}

/// The names of `units` as [`unescaped`] shows them, for a completion or a
/// hint. Templates are left out.
pub fn shown_units<'a>(units: impl IntoIterator<Item = &'a UnitName>) -> Vec<String> {
    units
        .into_iter()
        .filter(|unit| !unit.is_template())
        .map(|unit| unescaped(unit.as_str()).into_owned())
        .collect()
}

/// A unit name as people read it: systemd writes characters such as `-`
/// in a name's parts as `\x2d`. Anything else stays as it is, and so does a
/// name that would unescape to one the commands refuse, such as one with a
/// space or a character the terminal must not get.
pub fn unescaped(name: &str) -> Cow<'_, str> {
    if !name.contains(r"\x") {
        return Cow::Borrowed(name);
    }

    let bytes = name.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let escaped = bytes
            .get(at..at + 4)
            .and_then(|part| part.strip_prefix(br"\x"))
            .and_then(|hex| core::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());

        if let Some(escaped) = escaped {
            plain.push(escaped);
            at += 4;
        } else {
            plain.push(byte);
            at += 1;
        }
    }

    UnitName::new(String::from_utf8_lossy(&plain)).map_or(Cow::Borrowed(name), |plain| {
        Cow::Owned(plain.as_str().to_owned())
    })
}

//! `toggle list` and `toggle show`: the switches of Components, System
//! Tweaks, Gaming and the Setup Assistant.

#[cfg(test)]
mod tests;

use serde::Serialize;
use toolbox_catalog::{LoadProblem, ToggleCatalog, ToggleEntry};
use toolbox_cli::Exit;
use toolbox_cli::args::{EntryShow, ToggleList, TogglePage};
use toolbox_cli::output::Paint;
use toolbox_services::catalogs::{Catalogs, Toggles};
use toolbox_services::desktop;
use toolbox_state::Snapshot;

use super::change::Refused;
use super::lists::{self, ToggleRow, listing};
use super::out::{Out, OutputSettings, joined_or_none, print_one, warn};
use super::{catalogs, filter, snapshot};

/// One switch as `toggle show` prints it: its row of `toggle list`, then
/// what the catalog says of it.
#[derive(Debug, Serialize)]
pub struct Shown<'a> {
    #[serde(flatten)]
    row: &'a ToggleRow,
    description: &'a str,
    /// What tells whether it is on, such as `package docker`.
    checks: String,
    /// The packages and services it brings along.
    brings: Vec<String>,
}

pub fn list(list: &ToggleList, out: &mut Out<'_>) -> Exit {
    let catalogs = catalogs();
    warn_unread(out.settings(), unread(&catalogs, list.page));
    let rows = rows(&catalogs, list.page, &snapshot(&catalogs));

    let kind = if list.page == Some(TogglePage::Setup) {
        &listing::SETUP
    } else {
        &listing::SWITCHES
    };

    filter::print(&list.read, &rows, &filter::toggles(list), out, |rows| {
        listing::toggles(rows, kind)
    })
}

pub fn show(show: &EntryShow, out: &mut Out<'_>) -> Exit {
    let catalogs = catalogs();
    warn_unread(out.settings(), unread(&catalogs, None));
    let rows = rows(&catalogs, None, &snapshot(&catalogs));
    let pages = pages(&catalogs, None);
    let found = rows.iter().find(|row| row.id == show.id).and_then(|row| {
        pages
            .iter()
            .find_map(|(_, catalog)| catalog.entry(&show.id))
            .map(|entry| shown(row, entry))
    });

    let Some(shown) = found else {
        let refused = Refused::Unknown(format!(
            "no switch is called `{}`, see `toggle list`",
            show.id
        ))
        .hinted(show.id.as_str(), rows.iter().map(|row| row.id.as_str()));

        return refused.say(out);
    };

    print_one(show.read, &shown, out, text);
    Exit::Success
}

fn shown<'a>(row: &'a ToggleRow, entry: &'a ToggleEntry) -> Shown<'a> {
    let brings = entry
        .also()
        .iter()
        .map(|package| package.as_str().to_owned())
        .chain(
            entry
                .also_units()
                .iter()
                .map(|unit| unit.as_str().to_owned()),
        )
        .chain(
            entry
                .also_user_units()
                .iter()
                .map(|unit| format!("{unit} (yours)")),
        )
        .collect();

    Shown {
        row,
        description: entry.description(),
        checks: entry.check().to_string(),
        brings,
    }
}

fn text(paint: Paint, shown: &Shown<'_>) -> String {
    let brings = joined_or_none(&shown.brings);
    let available = if shown.row.available { "yes" } else { "no" };
    paint.facts(
        &shown.row.name,
        &[
            ("description", shown.description),
            ("id", shown.row.id.as_str()),
            ("page", shown.row.page),
            ("section", shown.row.section.as_str()),
            ("state", shown.row.label()),
            ("available", available),
            ("checks", &shown.checks),
            ("brings", &brings),
        ],
    )
}

/// The switches this system offers, only those of `page` when one is asked for.
pub fn rows(catalogs: &Catalogs, page: Option<TogglePage>, snapshot: &Snapshot) -> Vec<ToggleRow> {
    lists::toggles(&pages(catalogs, page), snapshot, &session_desktops())
}

pub fn session_desktops() -> Vec<String> {
    desktop::desktops(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
}

/// Why page catalogs did not load, only that of `page` when one is asked
/// for.
pub fn unread(catalogs: &Catalogs, page: Option<TogglePage>) -> impl Iterator<Item = &LoadProblem> {
    toggles(catalogs, page).filter_map(|(_, toggles)| toggles.catalog.as_ref().err())
}

/// The entries of a broken catalog are in no list, so each one is named.
pub fn warn_unread<'a>(
    settings: OutputSettings,
    problems: impl IntoIterator<Item = &'a LoadProblem>,
) {
    for problem in problems {
        warn(settings, &unread_note(problem));
    }
}

fn unread_note(problem: &LoadProblem) -> String {
    format!(
        "a catalog could not be read, so its entries are missing: {}",
        problem.detail()
    )
}

/// The page catalogs that loaded.
fn pages(catalogs: &Catalogs, page: Option<TogglePage>) -> Vec<(TogglePage, &ToggleCatalog)> {
    toggles(catalogs, page)
        .filter_map(|(listed, toggles)| toggles.catalog.as_ref().ok().map(|found| (listed, found)))
        .collect()
}

/// In page order, only `page` when one is asked for.
fn toggles(
    catalogs: &Catalogs,
    page: Option<TogglePage>,
) -> impl Iterator<Item = (TogglePage, &Toggles)> {
    [
        (TogglePage::Components, &catalogs.components),
        (TogglePage::Tweaks, &catalogs.settings),
        (TogglePage::Gaming, &catalogs.gaming),
        (TogglePage::Setup, &catalogs.setup),
    ]
    .into_iter()
    .filter(move |(listed, _)| page.is_none_or(|wanted| wanted == *listed))
}

//! Which rows a `list` shows: the ones its own filters and `--search`
//! keep. JSON holds the same rows, the text's summary still counts the
//! whole list and says how many are shown.

mod named;
#[cfg(test)]
mod tests;

use serde::Serialize;
use toolbox_cli::Exit;
use toolbox_cli::args::{
    AppsList, KernelsList, LocalesList, ReadList, Search, ServicesList, ToggleList,
};
use toolbox_cli::output::json;
use toolbox_core::features::services::Shown;
use toolbox_plan::Toggle;

use super::lists::{KernelRow, LocaleRow, ServiceRow, ToggleRow};
use super::out::{self, Listing};
use crate::out::Out;

type Wanted<'a, T> = Box<dyn Fn(&T) -> bool + 'a>;

/// The texts `--search` looks in: the name or id, and the shown name.
pub trait Named {
    fn names(&self) -> impl Iterator<Item = &str>;
}

/// What a list's own flags keep. A row stays when every flag given keeps it.
pub struct Filter<'a, T> {
    wanted: Vec<Wanted<'a, T>>,
}

impl<'a, T> Filter<'a, T> {
    pub fn all() -> Self {
        Self { wanted: Vec::new() }
    }

    /// `wanted` decides too, when its flag `given` is set.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub fn only(mut self, given: bool, wanted: impl Fn(&T) -> bool + 'a) -> Self {
        if given {
            self.wanted.push(Box::new(wanted));
        }

        self
    }
}

/// The rows that stay, `None` when no flag and no search narrow the list.
pub fn kept<'r, T>(
    rows: &'r [T],
    search: Option<&Search>,
    filter: &Filter<'_, T>,
) -> Option<Vec<&'r T>>
where
    T: Named,
{
    if search.is_none() && filter.wanted.is_empty() {
        return None;
    }

    Some(
        rows.iter()
            .filter(|row| filter.wanted.iter().all(|wanted| wanted(row)))
            .filter(|row| search.is_none_or(|search| search.matches(row.names())))
            .collect(),
    )
}

/// The whole list's summary with the count of the rows shown.
pub fn summary(whole: Option<String>, shown: usize) -> String {
    whole.map_or_else(
        || format!("{shown} shown"),
        |whole| format!("{whole}, {shown} shown"),
    )
}

pub fn narrow<'a>(whole: Listing<'a>, part: Listing<'a>, shown: usize) -> Listing<'a> {
    Listing {
        title: whole.title,
        summary: Some(summary(whole.summary, shown)),
        head: whole.head,
        rows: part.rows,
        hint: part.hint,
    }
}

pub fn print<T>(
    list: &ReadList,
    rows: &[T],
    filter: &Filter<'_, T>,
    out: &mut Out<'_>,
    show: impl for<'s> Fn(&'s [&'s T]) -> Listing<'s>,
) -> Exit
where
    T: Serialize + Named,
{
    let all: Vec<&T> = rows.iter().collect();
    let Some(part) = kept(rows, list.search.as_ref(), filter) else {
        return out::print(list.read(), &all, out, |all| show(all));
    };

    if list.json {
        write!(out, "{}", json(&part));
        return Exit::Success;
    }

    out::write_listing(narrow(show(&all), show(&part), part.len()), out)
}

/// [`print`] of a list with no flags of its own, only `--search`.
pub fn print_all<T>(
    list: &ReadList,
    rows: &[T],
    out: &mut Out<'_>,
    show: impl for<'s> Fn(&'s [&'s T]) -> Listing<'s>,
) -> Exit
where
    T: Serialize + Named,
{
    print(list, rows, &Filter::all(), out, show)
}

/// [`print_all`] of a list whose summary already says what it leaves out,
/// so a search adds no count of the shown rows.
pub fn print_whole<T>(
    list: &ReadList,
    rows: &[T],
    out: &mut Out<'_>,
    show: impl for<'s> Fn(&'s [&'s T]) -> Listing<'s>,
) -> Exit
where
    T: Serialize + Named,
{
    match kept(rows, list.search.as_ref(), &Filter::all()) {
        Some(part) if !list.json => {
            let all: Vec<&T> = rows.iter().collect();
            let whole = show(&all).summary;
            out::write_listing(
                Listing {
                    summary: whole,
                    ..show(&part)
                },
                out,
            )
        }
        _ => print_all(list, rows, out, show),
    }
}

/// Each flag keeps what the chip of its name on the Services page lists.
pub fn services(list: &ServicesList) -> Filter<'static, ServiceRow> {
    let keeps = |shown: Shown| move |row: &ServiceRow| shown.keeps(row.active, row.file_state);

    Filter::all()
        .only(list.running, keeps(Shown::Running))
        .only(list.failed, keeps(Shown::Failed))
        .only(list.enabled, keeps(Shown::Enabled))
        .only(list.disabled, keeps(Shown::Disabled))
        .only(list.masked, keeps(Shown::Masked))
        .only(list.dead, keeps(Shown::Dead))
}

/// An unknown state is neither on nor off.
pub fn toggles(list: &ToggleList) -> Filter<'static, ToggleRow> {
    Filter::all()
        .only(list.on, |row: &ToggleRow| row.state == Some(Toggle::On))
        .only(list.off, |row: &ToggleRow| row.state == Some(Toggle::Off))
}

pub fn apps(list: &AppsList) -> Filter<'static, ToggleRow> {
    Filter::all().only(list.installed, |row: &ToggleRow| {
        row.state == Some(Toggle::On)
    })
}

pub fn kernels(list: &KernelsList) -> Filter<'static, KernelRow> {
    Filter::all().only(list.installed, |row: &KernelRow| row.installed)
}

/// The system's locale counts as enabled, as its mark shows.
pub fn locales(list: &LocalesList) -> Filter<'static, LocaleRow> {
    Filter::all().only(list.enabled, |row: &LocaleRow| row.enabled || row.system)
}

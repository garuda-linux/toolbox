#[cfg(test)]
mod tests;

use core::iter;
use std::borrow::Cow;

use serde::Serialize;
use toolbox_cli::Exit;
use toolbox_cli::args::Read;
use toolbox_cli::output::{Row, json};
use toolbox_core::domains::{
    SystemUnitMasks, SystemUnits, UserUnitMasks, UserUnits, waiting_orders,
};
use toolbox_core::features::maintenance::{fell_back_to_pacman, queued_upgrader};
use toolbox_core::features::{Rejected, Unchecked};
use toolbox_core::{ChangeSet, ChangeView, Domain as _, SavedChanges, Summary, SummaryCode, plan};
use toolbox_plan::PackageName;
use toolbox_services::i18n::{FALLBACK, text_in};
use toolbox_services::queue::edit::Removal;
use toolbox_state::Snapshot;

use super::ready::rejected_words;
use super::said::{changes, words};
use super::store::Store;
use super::{Failed, restore};
use crate::apply;
use crate::out::{Listing, Out, warn, write_listing};

pub(super) const UPDATE_WITH_PACMAN: &str = "changes-update-with-pacman";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChangeRow {
    /// Counts from 1 in plan order, for `queue remove`.
    pub number: usize,
    pub domain: &'static str,
    /// The change's name within its kind, for `queue remove` too.
    #[serde(rename = "id")]
    pub key: String,
    /// The change in words, as the Changes list says it.
    pub change: String,
    /// The last run ended without a word in or before the change, so it may
    /// be half done.
    pub cut_off: bool,
    /// What the words name, for `queue remove` as well.
    #[serde(skip)]
    pub names: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Shown<'a> {
    pub changes: &'a [ChangeRow],
    /// Each step's command lines.
    pub steps: Vec<Vec<String>>,
    /// The queued AUR builds `steps` holds nothing of.
    pub builds_without_steps: Vec<PackageName>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unpicked {
    /// No change has that number or name. A hint may follow on its own
    /// line.
    Unknown(String),
    Ambiguous(String),
}

/// The saved queue against the system.
struct Restored {
    changes: ChangeSet,
    /// How many changes the system met meanwhile. Counted before the
    /// pages' guards, whose refusals are no met change.
    met: usize,
}

impl From<&ChangeRow> for Removal {
    fn from(row: &ChangeRow) -> Self {
        Self {
            domain: row.domain.to_owned(),
            key: row.key.clone(),
        }
    }
}

impl Unpicked {
    pub const fn exit(&self) -> Exit {
        match self {
            Self::Unknown(_) => Exit::Unavailable,
            Self::Ambiguous(_) => Exit::Usage,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::Unknown(message) | Self::Ambiguous(message) => message,
        }
    }
}

pub fn rows(views: &[ChangeView], words: impl Fn(&Summary) -> String) -> Vec<ChangeRow> {
    views
        .iter()
        .enumerate()
        .map(|(index, view)| ChangeRow {
            number: index + 1,
            domain: view.domain,
            key: view.key.clone(),
            change: words(&view.summary),
            cut_off: view.outcome.is_started(),
            names: names(&view.summary),
        })
        .collect()
}

/// The changes, numbered. `in_window` points at the window for the
/// apply.
pub fn listing(rows: &[ChangeRow], in_window: bool) -> Listing<'_> {
    let summary = changes(rows.len());

    let hint = if in_window {
        "the window holds this queue, apply it there"
    } else if rows.is_empty() {
        "garuda-toolbox queue add <change>"
    } else {
        "garuda-toolbox queue apply"
    };

    Listing {
        title: "Queued",
        summary: Some(summary),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                Row::plain([
                    Cow::from(row.number.to_string()),
                    if row.cut_off {
                        Cow::from(format!("{} (its run was cut off)", row.change))
                    } else {
                        Cow::from(row.change.as_str())
                    },
                ])
            })
            .collect(),
        hint: Some(Cow::Borrowed(hint)),
    }
}

/// The change of `rows` or `left_out` that `selector` names. Only those of
/// `rows` have a number, as `queue show` prints none for the others.
///
/// # Errors
///
/// [`Unpicked`] for no such change, or a name several changes share.
pub fn pick(
    rows: &[ChangeRow],
    left_out: &[ChangeRow],
    selector: &str,
) -> Result<Removal, Unpicked> {
    if let Ok(number) = selector.parse::<usize>() {
        return rows
            .iter()
            .find(|row| row.number == number)
            .map(Removal::from)
            .ok_or_else(|| {
                Unpicked::Unknown(format!(
                    "there is no queued change {number}, see `queue show`"
                ))
            });
    }

    let named = by_name(rows, left_out, selector);
    match named.as_slice() {
        [] => {
            let text = format!("no queued change is called `{selector}`, see `queue show`");
            let hint = toolbox_cli::suggest::did_you_mean(
                selector,
                rows.iter()
                    .chain(left_out)
                    .flat_map(|row| iter::once(&row.key).chain(&row.names))
                    .map(String::as_str),
            );

            Err(Unpicked::Unknown(match hint {
                Some(hint) => format!("{text}\n{hint}"),
                None => text,
            }))
        }
        [row] => Ok(Removal::from(*row)),
        several => Err(Unpicked::Ambiguous(format!(
            "`{selector}` names {} queued changes, take one back by its number, or a left out one by all its words, see `queue show`",
            several.len()
        ))),
    }
}

/// The changes `selector` names. A change's own name goes before what its
/// words name, so a group and the package of one name stay apart from
/// what only mentions them. The line `queue show` prints names one too.
fn by_name<'a>(
    rows: &'a [ChangeRow],
    left_out: &'a [ChangeRow],
    selector: &str,
) -> Vec<&'a ChangeRow> {
    let ways: [fn(&ChangeRow, &str) -> bool; 4] = [
        |row, name| row.key == name,
        is_service,
        |row, name| row.names.iter().any(|named| named == name),
        |row, name| row.change == name,
    ];

    ways.iter()
        .map(|is_named| {
            rows.iter()
                .chain(left_out)
                .filter(|row| is_named(row, selector))
                .collect::<Vec<_>>()
        })
        .find(|named| !named.is_empty())
        .unwrap_or_default()
}

/// What the words of a change name. The kernel parameters are one change,
/// which goes by each of them.
fn names(summary: &Summary) -> Vec<String> {
    let mut names = summary.values.clone();
    if matches!(
        summary.code,
        SummaryCode::GrubParametersAdd
            | SummaryCode::GrubParametersChange
            | SummaryCode::GrubParametersRemove
            | SummaryCode::SdbootParametersAdd
            | SummaryCode::SdbootParametersChange
            | SummaryCode::SdbootParametersRemove
    ) {
        let parameters = summary
            .values
            .iter()
            .flat_map(|list| list.split_whitespace());

        names.extend(parameters.map(str::to_owned));
    }

    names
}

/// A unit named without its type is a service, as the services commands
/// and systemctl take it.
fn is_service(row: &ChangeRow, selector: &str) -> bool {
    let units = [
        SystemUnits::ID,
        UserUnits::ID,
        SystemUnitMasks::ID,
        UserUnitMasks::ID,
    ];

    units.contains(&row.domain) && row.key.strip_suffix(".service") == Some(selector)
}

/// `queue show`. A change the system met meanwhile is left out, as the
/// window's Changes list leaves it out, and one line counts those. While a
/// run has the queue (`applied`) no change counts as cut off.
pub(super) fn print(
    store: &dyn Store,
    system: &Snapshot,
    applied: bool,
    read: Read,
    out: &mut Out<'_>,
) -> Exit {
    let settings = out.settings();
    let Restored { changes, met } = match store
        .saved()
        .map_err(Failed::Store)
        .map(|saved| restored_counting(&saved, system, |note| warn(settings, note)))
    {
        Ok(restored) => restored,
        Err(failed) => return failed.say(out),
    };

    let mut rows = rows(&changes.views(), words());
    for row in &mut rows {
        row.cut_off &= !applied;
    }

    let plan = plan(&changes);
    let builds = waiting_orders(&changes);

    if read.json {
        let steps = plan
            .steps()
            .iter()
            .map(|step| step.action.command_lines())
            .collect();

        write!(
            out,
            "{}",
            json(&Shown {
                changes: &rows,
                steps,
                builds_without_steps: builds,
            })
        );

        return Exit::Success;
    }

    let mut shown = listing(&rows, store.in_window());
    let hint = shown.hint.take();
    let exit = write_listing(shown, out);
    if let Some(line) = met_line(met) {
        writeln!(out, "{line}");
    }

    let builds = builds_unplanned(&builds);
    if builds.is_some() || !plan.steps().is_empty() {
        write!(out, "\n{}", apply::planned(out.paint(), &plan));
    }

    if let Some(line) = builds {
        writeln!(out, "{line}");
    }

    if let Some(hint) = hint {
        writeln!(out, "\n{}", out.paint().hint(&hint));
    }

    exit
}

/// Runs the pages' guards on `changes` and tells what they dropped from it or
/// gave another program. The saved queue keeps those until `queue apply` or
/// `queue remove`.
pub(super) fn rechecked(
    changes: &mut ChangeSet,
    system: &Snapshot,
    mut tell: impl FnMut(&str),
) -> Vec<Rejected> {
    let upgrader = queued_upgrader(changes);
    let rejected = Unchecked::all().recheck(changes, system);

    for gone in &rejected {
        tell(&format!("left out: {}", rejected_words(gone)));
    }

    if fell_back_to_pacman(upgrader, changes) {
        tell(&text_in(&FALLBACK, UPDATE_WITH_PACMAN));
    }

    rejected
}

fn restored_counting(saved: &SavedChanges, system: &Snapshot, tell: impl FnMut(&str)) -> Restored {
    let mut changes = restore(saved, system);
    let met = saved
        .changes
        .len()
        .saturating_sub(changes.to_saved().changes.len());

    let _told = rechecked(&mut changes, system, tell);
    Restored { changes, met }
}

/// The queued AUR builds the plan holds no steps of, as the queue keeps no
/// build order.
fn builds_unplanned(packages: &[PackageName]) -> Option<String> {
    match packages {
        [] => None,
        [one] => Some(format!(
            "The build of {one} from the AUR comes on top. Its steps are known once the apply has read its build order."
        )),
        several => Some(format!(
            "The builds of {} from the AUR come on top. Their steps are known once the apply has read their build orders.",
            toolbox_text::joined(several)
        )),
    }
}

fn met_line(met: usize) -> Option<String> {
    match met {
        0 => None,
        1 => Some("1 queued change is not listed, the system is like that already.".to_owned()),
        _ => Some(format!(
            "{met} queued changes are not listed, the system is like that already."
        )),
    }
}

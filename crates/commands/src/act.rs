//! The changing commands' side that reads the system and talks to the
//! terminal: the plan comes from [`super::change`], the run from
//! [`super::apply`].

#[cfg(test)]
pub mod tests;

use std::borrow::Cow;
use std::path::Path;

use serde::Serialize;
use tokio::runtime::Runtime;
use toolbox_catalog::ToggleCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, EntryArgs, KernelArgs, ReadList, TaskArgs, UnitArgs, UnitChange};
use toolbox_cli::output::{Mark, Row};
use toolbox_core::features::kernels::kernels_of;
use toolbox_core::features::maintenance::page::{AUR_UPGRADE, operation_keys, repairs, upgrader};
use toolbox_core::features::services::{asks_first as asks_first_unit, critical};
use toolbox_plan::{Plan, Toggle, UnitName, UnitOperation, UnitScope};
use toolbox_services::catalogs::Catalogs;
use toolbox_services::programs::Programs;
use toolbox_state::services::FileState;
use toolbox_system::systemd::{Systemd, UnitList, UnitLister as _};

use super::change::{self, KernelChange, Refused, UnitLookup};
use super::lists::listing::typed_unit;
use super::mirrors::RANK_MIRRORS;
use super::out::Listing;
use super::terminal::Terminal;
use super::{apply, catalogs, snapshot, system, unavailable};
use crate::out::Out;

#[derive(Clone, Serialize)]
struct TaskRow {
    id: String,
    available: bool,
    asks_first: bool,
}

impl super::filter::Named for TaskRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.id.as_str()].into_iter()
    }
}

pub fn toggle(args: &EntryArgs, want: Toggle, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let catalogs = catalogs();
    let planned = change::toggle(
        &toggle_pages(&catalogs),
        args.id.as_str(),
        want,
        &snapshot(&catalogs),
    );

    run(planned, args.confirm, None, runtime, out)
}

pub fn toggle_pages(catalogs: &Catalogs) -> Vec<&ToggleCatalog> {
    [
        &catalogs.components,
        &catalogs.settings,
        &catalogs.gaming,
        &catalogs.setup,
    ]
    .into_iter()
    .filter_map(|toggles| toggles.catalog.as_ref().ok())
    .collect()
}

pub fn app(args: &EntryArgs, want: Toggle, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let catalogs = catalogs();
    let planned = change::app(
        &catalogs.apps.apps,
        args.id.as_str(),
        want,
        &snapshot(&catalogs),
    );

    run(planned, args.confirm, None, runtime, out)
}

/// A service changed, its state read first so a start of a running unit
/// is refused as the page does.
pub fn service(change: UnitChange, args: &UnitArgs, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let scope = UnitScope::from_user(args.user);
    let listed = runtime.block_on(Systemd.list(scope));
    let (unit, lookup, known) = match unit_lookup(args, &listed) {
        Ok(found) => found,
        Err(refused) => return run(Err(refused), args.confirm, None, runtime, out),
    };

    // What the session lives on wants its name typed, as the window asks.
    let asks = match change {
        UnitChange::Stop => asks_first_unit(UnitOperation::Stop, unit),
        UnitChange::Restart => asks_first_unit(UnitOperation::Restart, unit),
        UnitChange::Mask => critical(unit),
        UnitChange::Start
        | UnitChange::Reload
        | UnitChange::Enable
        | UnitChange::Disable
        | UnitChange::Unmask => false,
    };

    let planned = change::service(change, scope, unit, lookup, &system())
        .map_err(|refused| refused.hinted(unit.as_str(), known.iter().map(String::as_str)));

    run(
        planned,
        args.confirm,
        asks.then_some(unit.as_str()),
        runtime,
        out,
    )
}

/// The unit the typed name stands for, as systemd names it, and the unit
/// names for a hint at a typo.
///
/// # Errors
///
/// As [`typed_unit`], for a name several units read as.
pub fn unit_lookup<'a>(
    args: &'a UnitArgs,
    listed: &'a UnitList,
) -> Result<(&'a UnitName, UnitLookup, Vec<String>), Refused> {
    let names = listed
        .iter()
        .flat_map(|units| units.iter())
        .map(|unit| &unit.name);

    let wanted = typed_unit(&args.unit, names.clone())?;
    let known = names.map(|name| name.as_str().to_owned()).collect();

    let lookup = match &listed {
        Ok(units) => {
            units
                .iter()
                .find(|unit| unit.name == *wanted)
                .map_or(UnitLookup::Missing, |unit| UnitLookup::Found {
                    active: unit.active,
                    masked: unit.file_state == FileState::Masked,
                    reload: unit.reload,
                })
        }
        Err(error) => {
            tracing::warn!("systemd's units could not be read: {error}");
            UnitLookup::Unread
        }
    };

    Ok((wanted, lookup, known))
}

pub fn kernel(
    args: &KernelArgs,
    change: KernelChange,
    runtime: &Runtime,
    out: &mut Out<'_>,
) -> Exit {
    let snapshot = system();
    let Some((kernels, _)) = kernels_of(&snapshot) else {
        return unavailable(change::DATABASES_UNREAD, out);
    };

    let settings = out.settings();
    let (planned, warning) = change::kernel(&kernels, &args.kernel, change, &snapshot, || {
        super::boot::read_menu(settings)
    });

    if let Some(text) = warning {
        super::out::warn(settings, &text);
    }

    run(planned, args.confirm, None, runtime, out)
}

pub fn task(args: &TaskArgs, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    if args.task.as_str() == RANK_MIRRORS {
        return super::mirrors::rank(args.confirm, runtime, out);
    }

    if args.task.as_str() == AUR_UPGRADE {
        let mut snapshot = system();
        super::root::sudo_route(out.settings(), &mut snapshot);
        let steps = super::aur_upgrade::of_system(out.settings(), &snapshot).after(Vec::new());

        return run(Ok(Plan::new(steps)), args.confirm, None, runtime, out);
    }

    let snapshot = system();
    let program = Programs::check().garuda_update;
    match change::task(args.task.as_str(), upgrader(&snapshot, program)) {
        Ok((plan, typed)) => run(Ok(plan), args.confirm, typed.as_deref(), runtime, out),
        Err(refused) => run(Err(refused), args.confirm, None, runtime, out),
    }
}

pub fn tasks(read: &ReadList, out: &mut Out<'_>) -> Exit {
    let exists = |path: &Path| path.exists();
    let common = operation_keys()
        .chain([AUR_UPGRADE, RANK_MIRRORS])
        .map(|id| TaskRow {
            id: id.to_owned(),
            available: true,
            asks_first: false,
        });

    let rows: Vec<TaskRow> = common
        .chain(repairs(exists).into_iter().map(|row| TaskRow {
            asks_first: row.repair.asks_first(),
            id: row.repair.key().to_owned(),
            available: row.available,
        }))
        .collect();

    super::filter::print_all(read, &rows, out, task_listing)
}

fn task_listing<'a>(rows: &[&'a TaskRow]) -> Listing<'a> {
    let available = rows.iter().filter(|row| row.available).count();
    let summary = format!("{}, {available} available", rows.len());
    let rows = rows
        .iter()
        .map(|row| {
            let (mark, note) = match (row.available, row.asks_first) {
                (false, _) => (Mark::Off, "not available"),
                (true, true) => (Mark::On, "asks first"),
                (true, false) => (Mark::On, ""),
            };

            Row::new(
                mark,
                [
                    Cow::from(row.id.as_str()),
                    Cow::from(note),
                    Cow::from(about(&row.id)),
                ],
            )
        })
        .collect();

    Listing {
        title: "Maintenance tasks",
        summary: Some(summary),
        head: &[],
        rows,
        hint: Some(Cow::Borrowed("garuda-toolbox maintenance run <task>")),
    }
}

/// What the task does, in the English words of the Maintenance page.
fn about(id: &str) -> String {
    let key = if id == RANK_MIRRORS {
        "maintenance-tool-chaotic-mirrors-detail".to_owned()
    } else if id == AUR_UPGRADE || operation_keys().any(|key| key == id) {
        format!("maintenance-op-{id}-detail")
    } else {
        format!("maintenance-repair-{id}-detail")
    };

    let text = toolbox_services::i18n::text_or_in(&toolbox_services::i18n::FALLBACK, &key, "");

    if text.is_empty() {
        tracing::warn!("no detail text for {key}");
    }

    text
}

pub fn run(
    planned: Result<Plan, Refused>,
    confirm: Confirm,
    typed: Option<&str>,
    runtime: &Runtime,
    out: &mut Out<'_>,
) -> Exit {
    match planned {
        Ok(plan) => apply::carry_out(
            plan,
            confirm,
            typed,
            runtime.handle(),
            super::root::launcher(out.settings()),
            &mut Terminal {
                color: out.settings().color,
            },
            out,
        ),
        Err(refused @ Refused::Interrupted(_)) => refused.exit(),
        Err(Refused::NothingToDo(_)) if confirm.json => {
            write!(out, "{}", apply::nothing_lines());
            Exit::Success
        }
        Err(refused @ Refused::NothingToDo(_)) => {
            writeln!(out, "{}", refused.message());
            refused.exit()
        }
        Err(refused) => {
            super::out::say_error(out, refused.message());
            refused.exit()
        }
    }
}

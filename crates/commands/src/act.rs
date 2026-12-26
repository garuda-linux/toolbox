//! The changing commands' side that reads the system and talks to the
//! terminal: the plan comes from [`super::change`], the run from
//! [`super::apply`].

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tokio::runtime::Runtime;
use toolbox_catalog::ToggleCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, EntryArgs, KernelArgs, ReadList, TaskArgs, UnitArgs, UnitChange};
use toolbox_cli::output::{Mark, Row};
use toolbox_core::features::kernels::kernels_of;
use toolbox_core::features::live::plan_chroot;
use toolbox_core::features::maintenance::page::upgrader;
use toolbox_core::features::maintenance::{Leftovers, RunTask, plan_now};
use toolbox_core::features::services::file_blocks_mask;
use toolbox_core::features::services::view::no_boot_switch;
use toolbox_plan::{Plan, PlannedAction, Toggle, UnitName, UnitScope};
use toolbox_services::catalogs::Catalogs;
use toolbox_services::programs::Programs;
use toolbox_state::Snapshot;
use toolbox_state::packages::template_of;
use toolbox_state::services::{ActiveState, Reload, UnitInfo};
use toolbox_system::systemd::{Systemd, UnitList, UnitLister as _};
use toolbox_system::{
    Libalpm, MachineSource as _, OrphanSource as _, SystemMachine, dead_links, link_roots,
};

use super::apply::ToRun;
use super::change::{self, FoundUnit, KernelChange, Refused, Switches, UnitLookup};
use super::lists::listing::{shown_units, typed_unit, unescaped};
use super::notes::{Notes, Queued};
use super::out::Listing;
use super::queue::{LiveReads, Queueable};
use super::terminal::Terminal;
use super::{apply, catalogs, snapshot, switches, system, unavailable};
use crate::out::Out;

#[derive(Clone, Serialize)]
struct TaskRow {
    id: &'static str,
    available: bool,
    asks_first: bool,
    description: Cow<'static, str>,
}

impl TaskRow {
    fn new(task: RunTask) -> Self {
        Self {
            id: task.key(),
            available: task
                .needs()
                .is_none_or(|program| Path::new(program).exists()),
            asks_first: task.question_id().is_some(),
            description: about(task),
        }
    }
}

impl Refused {
    /// Prints why nothing was done, as an error unless there is nothing to do.
    pub fn say(&self, out: &mut Out<'_>) -> Exit {
        match self {
            Self::NothingToDo(message) => writeln!(out, "{message}"),
            Self::Interrupted(_) => {}
            Self::Unknown(_)
            | Self::Usage(_)
            | Self::Rule(_)
            | Self::Unavailable(_)
            | Self::Unread(_, _)
            | Self::NoTerminal(_) => super::out::say_error(out, self.message()),
        }

        self.exit()
    }
}

impl super::filter::Named for TaskRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.id].into_iter()
    }
}

pub fn toggle(args: &EntryArgs, want: Toggle, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let catalogs = catalogs();
    switches::warn_unread(out.settings(), switches::unread(&catalogs, None));
    let pages = toggle_pages(&catalogs);
    let snapshot = snapshot(&catalogs);
    let queued = change::toggle(
        Switches {
            catalogs: &pages,
            desktops: &switches::session_desktops(),
        },
        args.id.as_str(),
        want,
        &snapshot,
    );

    let notes = Notes {
        pages: &pages,
        snapshot: &snapshot,
        system: &LiveReads::of(runtime, out),
    };

    let planned = notes.planned(&Queueable::Toggle(args, want), queued, out.settings());
    run(planned, args.confirm, runtime, out)
}

pub fn toggle_pages(catalogs: &Catalogs) -> Vec<&ToggleCatalog> {
    catalogs.loaded().collect()
}

pub fn app(args: &EntryArgs, want: Toggle, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let catalogs = catalogs();
    switches::warn_unread(out.settings(), &catalogs.apps.problem);
    let snapshot = snapshot(&catalogs);
    let queued = change::app(&catalogs.apps.apps, args.id.as_str(), want, &snapshot);

    let change = Queueable::App(args, want);
    run_change(&change, queued, (&snapshot, args.confirm), runtime, out)
}

/// A service changed, its state read first so a start of a running unit
/// is refused as the page does.
pub fn service(change: UnitChange, args: &UnitArgs, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let scope = UnitScope::from_user(args.user);
    let listed = runtime.block_on(Systemd.list(scope));
    let (unit, lookup, known) = match unit_lookup(args, &listed) {
        Ok(found) => found,
        Err(refused) => return run::<ToRun>(Err(refused), args.confirm, runtime, out),
    };

    let planned = change::at_once(change)
        .map_or_else(
            || {
                let snapshot = system();
                let queued = change::service(change, scope, unit, lookup, &snapshot);
                Notes::new(&snapshot, &LiveReads::of(runtime, out)).planned(
                    &Queueable::Unit(change, args),
                    queued,
                    out.settings(),
                )
            },
            |operation| {
                change::control(operation, scope, unit, lookup).map(|plan| ToRun {
                    plan,
                    typed: change::session_unit(change, unit),
                })
            },
        )
        .map_err(|refused| refused.hinted(unit.as_str(), known.iter().map(String::as_str)));

    run(planned, args.confirm, runtime, out)
}

/// The dead links of `unit` that start it in `scope`.
pub fn links_left(scope: UnitScope, unit: &UnitName) -> Vec<PathBuf> {
    links_below(&link_roots(scope), unit)
}

/// The dead links of `unit`, also of one whose name the lists show as
/// `unit`: systemd lists no deleted unit, so [`typed_unit`] cannot tell.
fn links_below(roots: &[PathBuf], unit: &UnitName) -> Vec<PathBuf> {
    dead_links(roots, |name| {
        name == unit.as_str() || unescaped(name) == unit.as_str()
    })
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
    let known = shown_units(names);

    let lookup = match listed {
        Ok(units) => {
            let listing = |name: &UnitName| units.iter().find(|unit| unit.name == *name);
            listing(wanted).map_or_else(
                || {
                    template_of(wanted)
                        .and_then(|template| listing(&template))
                        .map_or(UnitLookup::Missing, instance)
                },
                |unit| {
                    UnitLookup::Found(FoundUnit {
                        active: unit.active,
                        mask: unit.file_state.mask(),
                        own_file: file_blocks_mask(unit, UnitScope::from_user(args.user)),
                        reload: unit.reload,
                        no_boot_switch: no_boot_switch(unit.file_state),
                    })
                },
            )
        }
        Err(error) => {
            tracing::warn!("systemd's units could not be read: {error}");
            UnitLookup::Unread
        }
    };

    Ok((wanted, lookup, known))
}

/// systemd loads an instance only while it is in use: an instance it does
/// not list is stopped, with the mask and the boot switch of its
/// template. Its own mask would be a link of its own name.
const fn instance(template: &UnitInfo) -> UnitLookup {
    UnitLookup::Found(FoundUnit {
        active: ActiveState::Inactive,
        mask: template.file_state.mask(),
        own_file: false,
        reload: Reload::Unknown,
        no_boot_switch: no_boot_switch(template.file_state),
    })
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

    let queued = change::kernel(&kernels, &args.kernel, change, &snapshot);
    let change = Queueable::Kernel(args, change);
    run_change(&change, queued, (&snapshot, args.confirm), runtime, out)
}

/// The plan of `maintenance run aur-upgrade` with `steps`.
fn aur_planned(steps: Vec<PlannedAction>) -> Result<Plan, Refused> {
    if steps.is_empty() {
        return Err(Refused::nothing("no AUR package has an update"));
    }

    Ok(Plan::new(steps))
}

pub fn task(args: &TaskArgs, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let confirm = args.confirm;
    let task = match change::task(args.task.as_str()) {
        Ok(task) => task,
        Err(unknown) => return unknown.say(out),
    };

    let planned = match task {
        RunTask::RankMirrors => return super::mirrors::rank(confirm, runtime, out),
        RunTask::AurUpgrade => {
            let mut snapshot = system();
            super::root::sudo_route(out.settings(), &mut snapshot);
            aur_planned(super::aur_upgrade::of_system(out.settings(), &snapshot).after(Vec::new()))
        }
        RunTask::Operation(operation) => change::needless(operation, leftovers).map_or_else(
            || {
                let upgrader = upgrader(&system(), Programs::check().garuda_update);
                Ok(plan_now(operation.task(upgrader)))
            },
            Err,
        ),
        RunTask::Chroot => Ok(plan_chroot()),
        RunTask::Repair(repair) => Ok(repair.plan()),
    };

    let to_run = planned.map(|plan| ToRun {
        plan,
        typed: change::typed_task(task),
    });

    run(to_run, confirm, runtime, out)
}

/// The orphans and pacman's lock as the clean-up tasks find them.
fn leftovers() -> Leftovers {
    Leftovers {
        orphans: Libalpm::system()
            .orphans()
            .inspect_err(|error| tracing::warn!("the orphans are unknown: {error}"))
            .ok()
            .map(|orphans| orphans.len()),
        database_lock: SystemMachine::system()
            .database_locked()
            .inspect_err(|error| tracing::warn!("pacman's lock is unknown: {error}"))
            .ok(),
    }
}

pub fn tasks(read: &ReadList, out: &mut Out<'_>) -> Exit {
    let rows: Vec<TaskRow> = RunTask::all().map(TaskRow::new).collect();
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
                [Cow::from(row.id), Cow::from(note), row.description.clone()],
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
fn about(task: RunTask) -> Cow<'static, str> {
    toolbox_services::i18n::text_in(&toolbox_services::i18n::FALLBACK, task.detail_id())
}

/// A change of a page carried out now, after its notes.
pub fn run_change(
    change: &Queueable<'_>,
    queued: Result<Queued, Refused>,
    (snapshot, confirm): (&Snapshot, Confirm),
    runtime: &Runtime,
    out: &mut Out<'_>,
) -> Exit {
    let planned =
        Notes::new(snapshot, &LiveReads::of(runtime, out)).planned(change, queued, out.settings());

    run(planned, confirm, runtime, out)
}

pub fn run<P>(
    planned: Result<P, Refused>,
    confirm: Confirm,
    runtime: &Runtime,
    out: &mut Out<'_>,
) -> Exit
where
    P: Into<ToRun>,
{
    match planned {
        Ok(to_run) => apply::carry_out(
            to_run,
            confirm,
            runtime.handle(),
            super::root::launcher(out.settings()),
            &mut Terminal {
                color: out.settings().color,
            },
            out,
        ),
        Err(Refused::NothingToDo(text)) => apply::say_nothing(confirm, &text, out),
        Err(refused) => refused.say(out),
    }
}

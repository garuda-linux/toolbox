use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::ModuleArgs;
use toolbox_core::ChangeSet;
use toolbox_core::features::network::{
    Refusal as DriverRefusal, SwitchRefusal, driver_rows, plan_switch, set_blacklisted,
};
use toolbox_plan::{KernelModule, Plan, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::network::drivers::ModuleFacts;

use crate::act::run_change;
use crate::change::{Refused, why};
use crate::notes::{Queued, fresh};
use crate::out::Out;
use crate::queue::Queueable;
use crate::system;

pub(super) fn run_blacklist(
    args: &ModuleArgs,
    wish: Toggle,
    runtime: &Runtime,
    out: &mut Out<'_>,
) -> Exit {
    let snapshot = system();
    let queued = blacklist(args, wish, &snapshot);

    let change = Queueable::Driver(args, wish);
    run_change(&change, queued, (&snapshot, args.confirm), runtime, out)
}

/// # Errors
///
/// [`Refused::Unavailable`] without the drivers' read, as no change of
/// `module` can be planned then.
fn read_facts<'a>(
    module: &KernelModule,
    snapshot: &'a Snapshot,
) -> Result<&'a ModuleFacts, Refused> {
    snapshot
        .part()
        .ok_or_else(|| Refused::Unavailable(why::driver(DriverRefusal::Unavailable, module)))
}

/// `line` says that the list lacks `module`, with the nearest listed name.
fn not_listed(line: String, module: &KernelModule, facts: &ModuleFacts) -> Refused {
    let rows = driver_rows(facts, &ChangeSet::default());
    Refused::Unknown(line).hinted(module.as_str(), rows.iter().map(|row| row.name.as_str()))
}

/// The driver loaded or unloaded at once, as the drivers list's button
/// does.
///
/// # Errors
///
/// [`Refused`] without the drivers' read, for a module the list lacks,
/// or one already in that state.
pub fn switch(args: &ModuleArgs, load: Toggle, snapshot: &Snapshot) -> Result<Plan, Refused> {
    let module = &args.module;
    let facts = read_facts(module, snapshot)?;

    plan_switch(module, load, facts, snapshot).map_err(|refusal| {
        let line = why::driver_switch(refusal, module);
        match refusal {
            SwitchRefusal::NotListed => not_listed(line, module, facts),
            SwitchRefusal::AlreadyLoaded | SwitchRefusal::NotLoaded => Refused::nothing(line),
            SwitchRefusal::NoNetworkManager => Refused::Unavailable(line),
        }
    })
}

/// # Errors
///
/// [`Refused`] for a module that is no network driver here, or what the
/// page refuses.
pub fn blacklist(args: &ModuleArgs, wish: Toggle, snapshot: &Snapshot) -> Result<Queued, Refused> {
    fresh(
        || match wish {
            Toggle::On => format!("{} is blacklisted already", args.module),
            Toggle::Off => format!("{} is not blacklisted", args.module),
        },
        |changes| blacklist_onto(args, wish, snapshot, changes),
    )
}

/// # Errors
///
/// As [`blacklist`].
pub fn blacklist_onto(
    args: &ModuleArgs,
    wish: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let module = &args.module;
    let facts = read_facts(module, snapshot)?;

    set_blacklisted(module, wish, facts, changes, snapshot).map_err(|refusal| {
        let line = why::driver(refusal, module);
        match refusal {
            DriverRefusal::NotListed => not_listed(line, module, facts),
            DriverRefusal::OtherFile
            | DriverRefusal::Unavailable
            | DriverRefusal::Busy
            | DriverRefusal::Package(_) => Refused::page_rule(line),
        }
    })
}

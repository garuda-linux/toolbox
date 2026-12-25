mod interfaces;
mod radio;
mod services;
mod status;
#[cfg(test)]
mod tests;

use core::net::IpAddr;
use std::borrow::Cow;
use std::sync::Arc;

use interfaces::{InterfaceView, interface_views};
use radio::{Rfkill, radio};
use serde::Serialize;
use services::ServiceView;
#[cfg(test)]
use status::radio_listing;
use status::status;
use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, DriversCommand, ModuleArgs, NetworkCommand, Read, ReadList};
use toolbox_cli::output::{Mark, Row};
use toolbox_core::ChangeSet;
use toolbox_core::features::network::{
    Refusal as DriverRefusal, SwitchRefusal, driver_rows, flight_mode, plan_ping, plan_switch,
    plan_traceroute, radio_summary, set_blacklisted,
};
use toolbox_plan::{Bounded, HostName, KernelModule, Plan, Toggle, UnitScope};
use toolbox_services::address::{AddressProblem, AddressSource, lookup_address};
use toolbox_state::Snapshot;
use toolbox_state::network::drivers::ModuleFacts;
use toolbox_state::network::{RadioAccess, RadioKind};
use toolbox_system::systemd::{Systemd, UnitLister as _};
use toolbox_system::{NetworkSource, SystemNetwork, system_cards};
use toolbox_text::OutsideText;

use super::act::run;
use super::change::{Refused, fresh, why};
use super::out::{Listing, failure};
use super::terminal::Terminal;
use super::{json, system, unavailable};
use crate::out::Out;
use crate::ports;

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct StatusView {
    pub gateway: Option<IpAddr>,
    pub interface: Option<OutsideText>,
    /// One per activated Ethernet or Wi-Fi device. Empty while NetworkManager
    /// does not run.
    pub interfaces: Vec<InterfaceView>,
    #[serde(with = "toolbox_plan::option_as_bool")]
    pub wifi: Option<Toggle>,
    #[serde(with = "toolbox_plan::option_as_bool")]
    pub bluetooth: Option<Toggle>,
    #[serde(with = "toolbox_plan::option_as_bool")]
    pub flight_mode: Option<Toggle>,
    /// Radios are there and their switches cannot be read, as in a
    /// container without `/dev/rfkill`.
    #[serde(skip)]
    pub radios_unknown: bool,
    pub services: Vec<ServiceView>,
    /// The reads that failed with their reasons, so a script tells "no
    /// router" from a broken read. JSON has only the reads.
    #[serde(serialize_with = "serialize_unread")]
    pub unread: Vec<(Unread, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Unread {
    Router,
    Interfaces,
    Radios,
    Services,
}

impl Unread {
    const fn failure(self) -> &'static str {
        match self {
            Self::Router => "the router could not be read",
            Self::Interfaces => "the network interfaces could not be read",
            Self::Radios => "the radios could not be read",
            Self::Services => "the network services could not be read",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DriverLine {
    #[serde(rename = "id")]
    pub module: KernelModule,
    pub category: &'static str,
    pub loaded: bool,
    pub blacklisted: bool,
}

#[derive(Serialize)]
struct PublicAddress {
    address: String,
}

pub fn command(command: NetworkCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    match command {
        NetworkCommand::Show(read) => {
            let interfaces = || {
                runtime
                    .block_on(system_cards())
                    .map(|cards| interface_views(&cards))
            };

            let services = || {
                runtime
                    .block_on(Systemd.list(UnitScope::System))
                    .map(Arc::unwrap_or_clone)
            };

            status(read, &SystemNetwork::system(), interfaces, services, out)
        }
        NetworkCommand::Radio(args) => {
            let source: Arc<dyn NetworkSource> = Arc::new(SystemNetwork::system());
            let rfkill = Rfkill {
                access: source.radio_access(),
                actions: ports::radios(ports::mode_of(args.confirm), source),
            };

            let mut terminal = Terminal {
                color: out.settings().color,
            };

            radio(&args, &rfkill, &mut terminal, runtime.handle(), out)
        }
        NetworkCommand::Drivers(DriversCommand::List(read)) => drivers(&read, out),
        NetworkCommand::Drivers(DriversCommand::Blacklist(args)) => {
            let planned = blacklist(&args, Toggle::On, &system());
            run(planned, args.confirm, None, runtime, out)
        }
        NetworkCommand::Drivers(DriversCommand::Allow(args)) => {
            let planned = blacklist(&args, Toggle::Off, &system());
            run(planned, args.confirm, None, runtime, out)
        }
        NetworkCommand::Drivers(DriversCommand::Load(args)) => {
            let planned = switch(&args, Toggle::On, &system());
            run(planned, args.confirm, None, runtime, out)
        }
        NetworkCommand::Drivers(DriversCommand::Unload(args)) => {
            let planned = switch(&args, Toggle::Off, &system());
            run(planned, args.confirm, None, runtime, out)
        }
        NetworkCommand::PublicAddress(read) => {
            public_address(read, ports::address(ports::mode()).as_ref(), out)
        }
        NetworkCommand::Ping(args) => {
            let planned = ping(args.host, args.count, args.timeout);
            tests(planned, runtime, out)
        }
        NetworkCommand::Traceroute(args) => {
            let planned = traceroute(args.host, args.max_hops);
            tests(planned, runtime, out)
        }
    }
}

/// The drivers could not be read, so no driver change can be planned.
fn drivers_unread(module: &KernelModule) -> Refused {
    Refused::Unavailable(why::driver(DriverRefusal::Unavailable, module))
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
    let facts = snapshot
        .part::<ModuleFacts>()
        .ok_or_else(|| drivers_unread(module))?;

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
pub fn blacklist(args: &ModuleArgs, wish: Toggle, snapshot: &Snapshot) -> Result<Plan, Refused> {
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
    let facts = snapshot
        .part::<ModuleFacts>()
        .ok_or_else(|| drivers_unread(module))?;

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

/// # Errors
///
/// [`Refused::Rule`] for a number outside its bounds.
pub fn ping(host: HostName, count: u32, timeout: u32) -> Result<Plan, Refused> {
    Ok(plan_ping(
        host,
        bounded(count, "count")?,
        bounded(timeout, "timeout")?,
    ))
}

/// # Errors
///
/// [`Refused::Rule`] for a number outside its bounds.
pub fn traceroute(host: HostName, hops: u32) -> Result<Plan, Refused> {
    Ok(plan_traceroute(host, bounded(hops, "max-hops")?))
}

pub fn view(source: &dyn NetworkSource) -> StatusView {
    let mut unread = Vec::new();
    let route = source
        .default_route()
        .map_err(|error| unread.push((Unread::Router, error.to_string())))
        .ok();

    let radios = source
        .radios()
        .map_err(|error| unread.push((Unread::Radios, error.to_string())))
        .ok();

    let radios_unknown = source.radio_access() == RadioAccess::Missing
        && radios.iter().flatten().any(|radio| radio.kind.is_some());

    let radios = radios.filter(|_| !radios_unknown);
    let on = |kind: RadioKind| {
        radio_summary(radios.as_deref()?, kind).map(|summary| Toggle::from_on(!summary.blocked))
    };

    StatusView {
        interfaces: Vec::new(),
        gateway: route.as_ref().and_then(|route| route.gateway),
        interface: route.and_then(|route| route.interface),
        wifi: on(RadioKind::Wifi),
        bluetooth: on(RadioKind::Bluetooth),
        flight_mode: radios
            .as_deref()
            .map(|radios| Toggle::from_on(flight_mode(radios))),
        radios_unknown,
        services: Vec::new(),
        unread,
    }
}

fn drivers(read: &ReadList, out: &mut Out<'_>) -> Exit {
    let snapshot = system();
    let Some(facts) = snapshot.part::<ModuleFacts>() else {
        return unavailable("the drivers could not be read", out);
    };

    let rows: Vec<DriverLine> = driver_rows(facts, &ChangeSet::default())
        .into_iter()
        .map(|row| DriverLine {
            module: row.name.clone(),
            category: row.category.into_str(),
            loaded: row.loaded(),
            blacklisted: row.own || !row.other_files.is_empty(),
        })
        .collect();

    super::filter::print_all(read, &rows, out, driver_listing)
}

pub fn driver_listing<'a>(rows: &[&'a DriverLine]) -> Listing<'a> {
    let loaded = rows.iter().filter(|row| row.loaded).count();
    let blacklisted = rows.iter().filter(|row| row.blacklisted).count();

    Listing {
        title: "Network drivers",
        summary: Some(format!(
            "{}, {loaded} loaded, {blacklisted} blacklisted",
            rows.len()
        )),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                let (mark, state) = match (row.blacklisted, row.loaded) {
                    (true, _) => (Mark::Off, "blacklisted"),
                    (false, true) => (Mark::On, "loaded"),
                    (false, false) => (Mark::On, ""),
                };

                let cells = [row.module.as_str(), row.category, state];
                Row::new(mark, cells)
            })
            .collect(),
        hint: (!rows.is_empty()).then_some(Cow::Borrowed(
            "garuda-toolbox network drivers blacklist <module>",
        )),
    }
}

fn public_address(read: Read, source: &dyn AddressSource, out: &mut Out<'_>) -> Exit {
    match lookup_address(source) {
        Ok(address) => {
            write!(out, "{}", address_shown(address, read.json));
            Exit::Success
        }
        Err(problem) => {
            match problem {
                AddressProblem::NoAnswer(error) => {
                    failure(
                        out,
                        "the public address is not known",
                        Some(&error.to_string()),
                    );
                }
                AddressProblem::NotUnderstood => crate::say_error(
                    out,
                    "the public address is not known: the answer held no address",
                ),
            }

            Exit::Failure
        }
    }
}

fn address_shown(address: IpAddr, as_json: bool) -> String {
    if as_json {
        json(&PublicAddress {
            address: address.to_string(),
        })
    } else {
        format!("{address}\n")
    }
}

/// The tests change nothing, so they run without a question.
fn tests(planned: Result<Plan, Refused>, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let confirm = Confirm {
        yes: true,
        dry_run: false,
        json: false,
    };

    run(planned, confirm, None, runtime, out)
}

fn bounded<const MIN: u32, const MAX: u32>(
    value: u32,
    what: &str,
) -> Result<Bounded<MIN, MAX>, Refused> {
    Bounded::new(i64::from(value))
        .map_err(|_out| Refused::Rule(format!("--{what} must lie between {MIN} and {MAX}")))
}

fn serialize_unread<S>(unread: &[(Unread, String)], serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.collect_seq(unread.iter().map(|(what, _)| what))
}

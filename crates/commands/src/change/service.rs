use std::path::PathBuf;

use toolbox_cli::args::UnitChange;
use toolbox_cli::confirm::Typed;
use toolbox_core::ChangeSet;
use toolbox_core::features::services::view::NoBootSwitch;
use toolbox_core::features::services::{
    self, ControlRefusal, UnitNow, UnitWish, WishRefusal, asks_first, control_refusal,
    plan_control, wish_asks_first,
};
use toolbox_plan::{Plan, Toggle, UnitName, UnitOperation, UnitScope};
use toolbox_services::i18n::{Arg, FALLBACK, text_with_in};
use toolbox_state::Snapshot;
use toolbox_state::services::{ActiveState, Reload, UnitMask};

use super::{Refused, fresh};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitLookup {
    Found(FoundUnit),
    Missing,
    Unread,
}

/// What systemd says of a unit it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoundUnit {
    pub active: ActiveState,
    pub mask: UnitMask,
    /// [`services::file_blocks_mask`] of the unit.
    pub own_file: bool,
    pub reload: Reload,
    pub no_boot_switch: Option<NoBootSwitch>,
}

/// # Errors
///
/// [`Refused`] for a unit systemd lacks, or a start of a running unit
/// and a stop of a stopped one, as the page greys those out.
pub fn service(
    change: UnitChange,
    scope: UnitScope,
    unit: &UnitName,
    lookup: UnitLookup,
    snapshot: &Snapshot,
) -> Result<Plan, Refused> {
    let now = found(unit, lookup)?;

    let operation = match change {
        UnitChange::Start => UnitOperation::Start,
        UnitChange::Stop => UnitOperation::Stop,
        UnitChange::Restart => UnitOperation::Restart,
        UnitChange::Reload => UnitOperation::Reload,
        UnitChange::Enable | UnitChange::Disable | UnitChange::Mask | UnitChange::Unmask => {
            return fresh(
                || already(change, scope, unit),
                |changes| service_onto(change, scope, unit, lookup, snapshot, changes),
            );
        }
    };

    control_refusal(operation, now.active, now.mask, now.reload).map_or_else(
        || Ok(plan_control(operation, scope, unit.clone())),
        |refusal| Err(refused(unit, scope, refusal)),
    )
}

/// At boot and masks go through the queue, so the plan is the window's.
/// The others run at once and never wait in the queue.
///
/// # Errors
///
/// [`Refused`] for a unit systemd lacks, a change that runs at once, or
/// an At boot change of a unit masked once `changes` is applied.
#[expect(
    clippy::too_many_arguments,
    reason = "the arguments of `service` and the queue the change joins"
)]
pub fn service_onto(
    change: UnitChange,
    scope: UnitScope,
    unit: &UnitName,
    lookup: UnitLookup,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let found = found(unit, lookup)?;
    let on = Toggle::from_on(matches!(change, UnitChange::Enable | UnitChange::Mask));

    let wish = match change {
        UnitChange::Mask | UnitChange::Unmask => UnitWish::Masked(on),
        UnitChange::Enable | UnitChange::Disable => match found.no_boot_switch {
            Some(why) => return Err(Refused::Rule(no_switch(unit, scope, why))),
            None => UnitWish::AtBoot(on),
        },
        UnitChange::Start | UnitChange::Stop | UnitChange::Restart | UnitChange::Reload => {
            return Err(Refused::Rule(format!(
                "{unit} changes at once, never through the queue"
            )));
        }
    };

    let now = UnitNow {
        scope,
        name: unit.clone(),
        mask: found.mask,
        own_file: found.own_file,
    };

    services::queue(changes, now, wish, snapshot).map_err(|refusal| match refusal {
        WishRefusal::Unit(refusal) => refused(unit, scope, refusal),
        WishRefusal::Package(rule) => {
            let along = Some(rule.subject.as_str());
            crate::packages::kept_package(unit.as_str(), rule.refusal, along)
        }
    })
}

/// Stopping, restarting, disabling or masking what the session lives on,
/// with the risk the page names.
pub fn session_unit(change: UnitChange, unit: &UnitName) -> Option<Typed> {
    let asks = match change {
        UnitChange::Stop => asks_first(UnitOperation::Stop, unit),
        UnitChange::Restart => asks_first(UnitOperation::Restart, unit),
        UnitChange::Disable => wish_asks_first(UnitWish::AtBoot(Toggle::Off), unit),
        UnitChange::Mask => wish_asks_first(UnitWish::Masked(Toggle::On), unit),
        UnitChange::Start | UnitChange::Reload | UnitChange::Enable | UnitChange::Unmask => false,
    };

    asks.then(|| Typed {
        name: unit.to_string(),
        risk: text_with_in(
            &FALLBACK,
            "services-ask-why",
            &[("unit", Arg::from(unit.as_str()))],
        ),
    })
}

fn refused(unit: &UnitName, scope: UnitScope, refusal: ControlRefusal) -> Refused {
    match refusal {
        ControlRefusal::Running => Refused::nothing(format_args!("{unit} runs already")),
        ControlRefusal::Stopped => Refused::nothing(format_args!("{unit} is not running")),
        ControlRefusal::Masked | ControlRefusal::MaskedAtBoot => Refused::Rule(format!(
            "{unit} is masked, unmask it first with `services unmask`"
        )),
        ControlRefusal::MaskedAtRuntime => Refused::Rule(format!(
            "{unit} is masked at runtime, by a program or by systemd at boot, which `services unmask` \
             cannot lift\nlift a mask made by hand with: {} unmask --runtime {unit}",
            match scope {
                UnitScope::System => "sudo systemctl",
                UnitScope::User => "systemctl --user",
            }
        )),
        ControlRefusal::NotRunning => Refused::Rule(format!(
            "{unit} is not running, start it instead of reloading it"
        )),
        ControlRefusal::CannotReload => Refused::Rule(format!(
            "{unit} cannot reload its configuration, restart it instead"
        )),
        ControlRefusal::StartsWithApply => Refused::Rule(format!(
            "{unit} is queued to start {}, take that back first with `queue add services disable`",
            started(scope)
        )),
        ControlRefusal::OwnFile => Refused::Rule(format!(
            "{unit} has its own unit file where systemd puts a mask, so systemd cannot mask it"
        )),
    }
}

fn found(unit: &UnitName, lookup: UnitLookup) -> Result<FoundUnit, Refused> {
    let missing = || {
        Err(Refused::Unknown(format!(
            "there is no unit {unit}, see `services list`"
        )))
    };

    match lookup {
        _ if unit.is_template() => missing(),
        UnitLookup::Found(found) => Ok(found),
        UnitLookup::Missing => missing(),
        UnitLookup::Unread => Err(Refused::Unavailable(
            "not available: systemd could not be asked for its units".to_owned(),
        )),
    }
}

/// When an enabled unit starts: those of an account start with its login.
pub const fn started(scope: UnitScope) -> &'static str {
    match scope {
        UnitScope::System => "at boot",
        UnitScope::User => "at login",
    }
}

/// Why an At boot or mask change of `unit` has nothing to do.
fn already(change: UnitChange, scope: UnitScope, unit: &UnitName) -> String {
    let started = started(scope);
    match change {
        UnitChange::Enable => format!("{unit} starts {started} already"),
        UnitChange::Disable => format!("{unit} does not start {started}"),
        UnitChange::Mask => format!("{unit} is masked already"),
        UnitChange::Unmask => format!("{unit} is not masked"),
        UnitChange::Start | UnitChange::Stop | UnitChange::Restart | UnitChange::Reload => {
            format!("{unit} is as asked already")
        }
    }
}

/// `refused` of `change`, or [`dead_link`] for a switch-off that has nothing
/// to do.
pub fn left_links(
    refused: Refused,
    change: UnitChange,
    (scope, unit): (UnitScope, &UnitName),
    links: impl FnOnce() -> Vec<PathBuf>,
) -> Refused {
    if change != UnitChange::Disable
        || !matches!(refused, Refused::NothingToDo(_) | Refused::Unknown(_))
    {
        return refused;
    }

    dead_link(scope, unit, &links()).unwrap_or(refused)
}

/// Says that a deleted unit file left `links` behind. systemd names no such
/// unit, so nothing here can switch it off, and a file put back would start
/// with them.
pub fn dead_link(scope: UnitScope, unit: &UnitName, links: &[PathBuf]) -> Option<Refused> {
    if links.is_empty() {
        return None;
    }

    let left = format!(
        "{unit} has no unit file any more, but the link that started it {} is still there",
        started(scope)
    );

    let commands = links.iter().map(|link| {
        let rm = if link.starts_with("/etc") {
            "sudo rm"
        } else {
            "rm"
        };

        format!("remove it with: {rm} '{}'", link.display())
    });

    let message: Vec<String> = core::iter::once(left).chain(commands).collect();
    Some(Refused::Rule(message.join("\n")))
}

/// `systemctl enable` and `disable` leave such a unit as it is.
fn no_switch(unit: &UnitName, scope: UnitScope, why: NoBootSwitch) -> String {
    let what = match why {
        NoBootSwitch::Static => "is static: its unit file has no [Install] section",
        NoBootSwitch::Transient => "is temporary: systemd made it at runtime",
    };

    format!(
        "{unit} {what}, so there is no start {} to switch",
        started(scope)
    )
}

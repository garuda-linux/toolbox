//! `tweaks`: the System Tweaks page's DNS servers, Wi-Fi backend, hblock
//! and garuda-update options, each queued as the page queues it.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use serde::Serialize;
use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{ReadList, TweaksCommand};
use toolbox_cli::output::{Mark, Row};
use toolbox_core::ChangeSet;
use toolbox_core::features::tweaks::view::{Choices, Flip, Pick};
use toolbox_core::features::tweaks::{self, Tweak};
use toolbox_plan::{DnsProvider, GarudaUpdateFlag, Toggle, VariantArray as _};
use toolbox_state::Snapshot;

use crate::act::run_change;
use crate::change::{Refused, why};
use crate::notes::fresh;
use crate::out::{Listing, Out};
use crate::queue::Queueable;
use crate::{filter, system};

/// What a part reads as before its probe delivered it.
const NOT_READ: &str = "not read";

#[derive(Clone, Serialize)]
struct TweakRow {
    /// The word that names the tweak, the last of `command`.
    id: String,
    /// The words of `tweaks` before the value, such as `update-flag update-aur`.
    #[serde(skip)]
    command: String,
    value: String,
    #[serde(skip)]
    mark: Mark,
}

impl TweakRow {
    fn new(command: String, value: &str, mark: Mark) -> Self {
        Self {
            id: command
                .rsplit_once(' ')
                .map_or(command.as_str(), |(_, id)| id)
                .to_owned(),
            command,
            value: value.to_owned(),
            mark,
        }
    }
}

impl filter::Named for TweakRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.command.as_str()].into_iter()
    }
}

pub fn command(command: &TweaksCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let snapshot = system();
    let confirm = match command {
        TweaksCommand::List(read) => return list(read, &snapshot, out),
        TweaksCommand::Dns(args) => args.confirm,
        TweaksCommand::WifiBackend(args) => args.confirm,
        TweaksCommand::Hblock(args) => args.confirm,
        TweaksCommand::UpdateFlag(args) => args.confirm,
    };

    let queued = fresh(
        || unchanged(command, &snapshot),
        |changes| onto(command, &snapshot, changes),
    );

    let change = Queueable::Tweak(command);
    run_change(&change, queued, (&snapshot, confirm), runtime, out)
}

/// The page's wish behind `command`, onto `changes`. A wish the system
/// already fulfils is not queued, as on the page. `list` wishes nothing.
///
/// # Errors
///
/// [`Refused`] when the page refuses the wish.
pub fn onto(
    command: &TweaksCommand,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let tweak = match command {
        TweaksCommand::List(_) => return Ok(()),
        TweaksCommand::Dns(args) => Tweak::Dns(args.provider),
        TweaksCommand::WifiBackend(args) => Tweak::Wifi(args.backend),
        TweaksCommand::Hblock(args) => Tweak::Hblock(Toggle::from_on(args.state.on())),
        TweaksCommand::UpdateFlag(args) => Tweak::Flag(args.flag, Toggle::from_on(args.state.on())),
    };

    tweaks::queue(changes, tweak, snapshot)
        .map_err(|refusal| Refused::page_rule(why::account(refusal)))
}

/// Why `command` has nothing to do, in the words of `tweaks list`.
fn unchanged(command: &TweaksCommand, snapshot: &Snapshot) -> String {
    let id = match command {
        TweaksCommand::List(_) | TweaksCommand::Dns(_) => "dns".to_owned(),
        TweaksCommand::WifiBackend(_) => "wifi-backend".to_owned(),
        TweaksCommand::Hblock(_) => "hblock".to_owned(),
        TweaksCommand::UpdateFlag(args) => format!("update-flag {}", args.flag.into_str()),
    };

    rows(snapshot)
        .into_iter()
        .find(|row| row.command == id)
        .map_or_else(
            || format!("{id} is as asked already"),
            |row| format!("{} is {} already", row.command, row.value),
        )
}

/// What the page shows with nothing queued.
fn rows(snapshot: &Snapshot) -> Vec<TweakRow> {
    let choices = Choices::of(snapshot, &ChangeSet::default(), None);

    let row = |command: &str, shown: Option<(Mark, &str)>| {
        let (mark, value) = shown.unwrap_or((Mark::Unknown, NOT_READ));
        TweakRow::new(command.to_owned(), value, mark)
    };

    let on_off = |flip: Flip| {
        flip.known().then_some(if flip.on() {
            (Mark::On, "on")
        } else {
            (Mark::Off, "off")
        })
    };

    let flag_state = |flag: GarudaUpdateFlag| {
        let flags = choices.flags.as_deref()?;
        let (_, flip) = flags.iter().find(|(listed, _)| *listed == flag)?;
        on_off(*flip)
    };

    let custom_dns = choices
        .custom_dns
        .map(|address| format!("custom {address}"));

    [
        row(
            "dns",
            shown(&choices.dns)
                .map(DnsProvider::into_str)
                .or(custom_dns.as_deref())
                .map(|value| (Mark::Blank, value)),
        ),
        row(
            "wifi-backend",
            shown(&choices.wifi).map(|backend| (Mark::Blank, backend.into_str())),
        ),
        row("hblock", on_off(choices.hblock)),
    ]
    .into_iter()
    .chain(GarudaUpdateFlag::VARIANTS.iter().map(|&flag| {
        row(
            &format!("update-flag {}", flag.into_str()),
            flag_state(flag),
        )
    }))
    .collect()
}

fn shown<T>(pick: &Pick<T>) -> Option<&T> {
    pick.options.get(pick.shown?)
}

fn list(read: &ReadList, snapshot: &Snapshot, out: &mut Out<'_>) -> Exit {
    filter::print_all(read, &rows(snapshot), out, listing)
}

fn listing<'a>(rows: &[&'a TweakRow]) -> Listing<'a> {
    Listing {
        title: "System Tweaks",
        summary: Some(rows.len().to_string()),
        head: &[],
        rows: rows
            .iter()
            .map(|row| Row::new(row.mark, [&row.command, &row.value]))
            .collect(),
        hint: Some(Cow::Borrowed("garuda-toolbox tweaks dns cloudflare")),
    }
}

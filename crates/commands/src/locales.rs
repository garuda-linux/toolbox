#[cfg(test)]
mod tests;

use std::borrow::Cow;

use serde::Serialize;
use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{
    LocaleArgs, LocalesCommand, LocalesList, PackArgs, PacksCommand, ReadList,
};
use toolbox_cli::output::{Mark, Row};
use toolbox_core::ChangeSet;
use toolbox_core::features::locales::view::{list_unread, system_unread, toggle_pack};
use toolbox_core::features::locales::{
    Refusal as LocaleRefusal, all_rows, choose_system, language_packs, toggle, wanted_enabled,
};
use toolbox_plan::{LocaleEntry, LocaleName, PackageName, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::act::run_change;
use super::change::{DATABASES_UNREAD, Refused, page_edit, why};
use super::notes::{Queued, fresh};
use super::out::{Listing, warn};
use super::queue::Queueable;
use super::{filter, listing, lists, spinner, system, unavailable};
use crate::out::Out;

const CONF_UNREAD: &str = "/etc/locale.conf could not be read";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PackRow {
    #[serde(rename = "id")]
    pub package: PackageName,
    pub program: PackageName,
    pub locale: LocaleName,
    pub installed: bool,
}

pub fn command(command: LocalesCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let snapshot = spinner::while_reading(out.spin(), system);
    match command {
        LocalesCommand::List(list) => print(&list, &snapshot, out),
        LocalesCommand::Enable(args) => {
            let change = Queueable::Locale(&args, Toggle::On);
            let queued = switch(&args, Toggle::On, &snapshot);
            run_change(&change, queued, (&snapshot, args.confirm), runtime, out)
        }
        LocalesCommand::Disable(args) => {
            let change = Queueable::Locale(&args, Toggle::Off);
            let queued = switch(&args, Toggle::Off, &snapshot);
            run_change(&change, queued, (&snapshot, args.confirm), runtime, out)
        }
        LocalesCommand::System(args) => {
            let change = Queueable::SystemLocale(&args);
            let queued = system_locale(&args, &snapshot);
            run_change(&change, queued, (&snapshot, args.confirm), runtime, out)
        }
        LocalesCommand::Packs(PacksCommand::List(read)) => packs(&read, &snapshot, out),
        LocalesCommand::Packs(PacksCommand::Install(args)) => {
            run_pack(&args, Toggle::On, &snapshot, runtime, out)
        }
        LocalesCommand::Packs(PacksCommand::Remove(args)) => {
            run_pack(&args, Toggle::Off, &snapshot, runtime, out)
        }
    }
}

fn run_pack(
    args: &PackArgs,
    want: Toggle,
    snapshot: &Snapshot,
    runtime: &Runtime,
    out: &mut Out<'_>,
) -> Exit {
    let change = Queueable::Pack(args, want);
    let queued = pack(args, want, snapshot);
    run_change(&change, queued, (snapshot, args.confirm), runtime, out)
}

fn print(list: &LocalesList, snapshot: &Snapshot, out: &mut Out<'_>) -> Exit {
    if let Err(refused) = list_read(snapshot) {
        return refused.say(out);
    }

    if system_unread(snapshot) {
        warn(
            out.settings(),
            &format!("{CONF_UNREAD}. The locale of the system is not marked"),
        );
    }

    let rows = lists::locales(snapshot);
    filter::print(
        &list.read,
        &rows,
        &filter::locales(list),
        out,
        listing::locales,
    )
}

/// # Errors
///
/// [`Refused::Unavailable`] when a file of the locale list could not be
/// read, so what is enabled is not known.
fn list_read(snapshot: &Snapshot) -> Result<(), Refused> {
    if let Some(path) = list_unread(snapshot) {
        return Err(Refused::unread(&format!("{path} could not be read")));
    }

    Ok(())
}

/// # Errors
///
/// [`Refused::Unavailable`] when `/etc/locale.conf` could not be read, so
/// what the system uses is not known.
fn system_read(snapshot: &Snapshot) -> Result<(), Refused> {
    if system_unread(snapshot) {
        return Err(Refused::unread(CONF_UNREAD));
    }

    Ok(())
}

/// # Errors
///
/// [`Refused`] for a locale glibc does not offer here, the system's own
/// one switched off, or a file that could not be read.
pub fn switch(args: &LocaleArgs, want: Toggle, snapshot: &Snapshot) -> Result<Queued, Refused> {
    let state = if want.is_on() {
        "enabled already"
    } else {
        "not enabled"
    };

    fresh(
        || format!("{} is {state}", args.locale),
        |changes| switch_onto(args, want, snapshot, changes),
    )
}

/// # Errors
///
/// As [`switch`].
pub fn switch_onto(
    args: &LocaleArgs,
    want: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    list_read(snapshot)?;
    if !want.is_on() {
        system_read(snapshot)?;
    }

    let entry = offered(args, snapshot, changes)?;

    page_edit(changes, snapshot, why::locale, |changes, snapshot| {
        toggle(&entry, want, changes, snapshot)
    })
}

fn offered(
    args: &LocaleArgs,
    snapshot: &Snapshot,
    changes: &ChangeSet,
) -> Result<LocaleEntry, Refused> {
    all_rows(snapshot, changes)
        .into_iter()
        .find(|row| row.entry.locale == args.locale)
        .map(|row| row.entry)
        .ok_or_else(|| {
            Refused::Unknown(format!(
                "`{}` is no locale this system offers, see `locales list`",
                args.locale
            ))
            .hinted(
                args.locale.as_str(),
                super::names::locale_names(snapshot)
                    .iter()
                    .map(String::as_str),
            )
        })
}

/// The system's language, which must be enabled already.
///
/// # Errors
///
/// [`Refused`] for a name that is no locale or one the page refuses.
pub fn system_locale(args: &LocaleArgs, snapshot: &Snapshot) -> Result<Queued, Refused> {
    fresh(
        || format!("{} is the system language already", args.locale),
        |changes| system_locale_onto(args, snapshot, changes),
    )
}

/// # Errors
///
/// As [`system_locale`].
pub fn system_locale_onto(
    args: &LocaleArgs,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    list_read(snapshot)?;
    system_read(snapshot)?;
    let locale = offered(args, snapshot, changes)?.locale;

    page_edit(changes, snapshot, why::locale, |changes, snapshot| {
        choose_system(locale, changes, snapshot)
    })
}

/// # Errors
///
/// As [`pack_onto`].
pub fn pack(args: &PackArgs, want: Toggle, snapshot: &Snapshot) -> Result<Queued, Refused> {
    let state = if want.is_on() {
        "installed already"
    } else {
        "not installed"
    };

    fresh(
        || format!("{} is {state}", args.package),
        |changes| pack_onto(args, want, snapshot, changes),
    )
}

/// # Errors
///
/// [`Refused::Unknown`] for a package that is no pack of a locale enabled
/// after `changes`, [`Refused::Unavailable`] while those or the packages are
/// not known.
pub fn pack_onto(
    args: &PackArgs,
    want: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    list_read(snapshot)?;
    let package = &args.package;

    toggle_pack(package, want, changes, snapshot).map_err(|refused| match refused.refusal {
        LocaleRefusal::PackNotListed => no_pack(package, snapshot, changes),
        LocaleRefusal::Package(kept) => {
            let along = Some(refused.subject.as_str());
            crate::packages::kept_package(package.as_str(), kept, along)
        }
        LocaleRefusal::SystemLocale
        | LocaleRefusal::Category(_)
        | LocaleRefusal::LastLocale
        | LocaleRefusal::NotEnabled
        | LocaleRefusal::SystemUnread => Refused::page_rule(why::locale(refused.refusal)),
    })
}

fn no_pack(package: &PackageName, snapshot: &Snapshot, changes: &ChangeSet) -> Refused {
    let Some(rows) = pack_rows(snapshot, changes) else {
        return Refused::databases_unread();
    };

    let known = rows.iter().map(|row| row.package.as_str());
    let text = format!("`{package}` is no language pack here, see `locales packs list`");

    Refused::Unknown(text).hinted(package.as_str(), known)
}

/// The packs of the locales enabled after `changes`, `None` without
/// pacman's databases.
pub fn pack_rows(snapshot: &Snapshot, changes: &ChangeSet) -> Option<Vec<PackRow>> {
    let offered = snapshot.part::<SyncPackages>()?;
    let installed = snapshot.part::<InstalledPackages>()?;
    let enabled = wanted_enabled(snapshot, changes);

    Some(
        language_packs(&enabled, offered, installed)
            .into_iter()
            .map(|pack| PackRow {
                installed: installed.0.contains(&pack.package),
                package: pack.package.clone(),
                program: pack.base.clone(),
                locale: pack.locale.clone(),
            })
            .collect(),
    )
}

fn packs(read: &ReadList, snapshot: &Snapshot, out: &mut Out<'_>) -> Exit {
    if let Err(refused) = list_read(snapshot) {
        return refused.say(out);
    }

    match pack_rows(snapshot, &ChangeSet::default()) {
        Some(rows) => filter::print_all(read, &rows, out, pack_listing),
        None => unavailable(DATABASES_UNREAD, out),
    }
}

/// The packs, on when installed, with the command that installs the
/// rest.
pub fn pack_listing<'a>(rows: &[&'a PackRow]) -> Listing<'a> {
    let installed = rows.iter().filter(|row| row.installed).count();
    let hint = if installed < rows.len() {
        Some("garuda-toolbox locales packs install <package>")
    } else if rows.is_empty() {
        None
    } else {
        Some("garuda-toolbox locales packs remove <package>")
    };

    Listing {
        title: "Language packs",
        summary: Some(format!("{}, {installed} installed", rows.len())),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                let (mark, state) = if row.installed {
                    (Mark::On, "installed")
                } else {
                    (Mark::Off, "")
                };

                let cells = [row.package.as_str(), row.locale.as_str(), state];
                Row::new(mark, cells)
            })
            .collect(),
        hint: hint.map(Cow::Borrowed),
    }
}

//! The locale list, the system language with its choices, and the
//! language packs.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use toolbox_plan::{LocaleEntry, LocaleName, PackageName, Toggle};
use toolbox_state::locales::{
    CurrentSystemLocale, EnabledLocales, LanguageName, LocaleNames, SupportedLocales,
};
use toolbox_state::parts::{InstalledPackages, SyncPackages};
use toolbox_state::probes::{Probe, Read};

use crate::domains::{Packages, SystemLocales};
use crate::features::locales::packs::is_named_as_pack;
use crate::features::locales::{
    LanguagePack, LocaleRow, PackOrder, PackRow, Refusal, all_rows, is_enabled, language_packs,
    pack_pick, wanted_enabled, wanted_locale_names,
};
use crate::features::missing::part_or_why;
use crate::features::packages::{clash, queue};
use crate::features::toggles::Subject;
use crate::features::{Refused, Rejected, Why, reject, reject_refused};
use crate::{ChangeSet, Single, Snapshot};

/// The language and territory of a locale, `None` where the system names
/// none.
pub type LocaleWords = (Option<String>, Option<String>);

pub fn locales_known(snapshot: &Snapshot) -> bool {
    snapshot.part::<SupportedLocales>().is_some() && snapshot.part::<EnabledLocales>().is_some()
}

/// The file of the locale list whose read failed.
pub fn list_unread(snapshot: &Snapshot) -> Option<&'static str> {
    let supported = snapshot.part::<SupportedLocales>();
    let enabled = snapshot.part::<EnabledLocales>();

    if Read::of(snapshot, supported, &[Probe::SupportedLocales]) == Read::Failed {
        Some("/usr/share/i18n/SUPPORTED")
    } else if Read::of(snapshot, enabled, &[Probe::EnabledLocales]) == Read::Failed {
        Some("/etc/locale.gen")
    } else {
        None
    }
}

/// Whether the read of `/etc/locale.conf` failed, so which locale the
/// system uses is not known.
pub fn system_unread(snapshot: &Snapshot) -> bool {
    let current = snapshot.part::<CurrentSystemLocale>();

    Read::of(snapshot, current, &[Probe::SystemLocale]) == Read::Failed
}

/// Every locale row, as `features::locales::all_rows` orders them. Empty
/// until the locales are known.
pub fn locales(snapshot: &Snapshot, changes: &ChangeSet) -> Vec<LocaleRow> {
    if !locales_known(snapshot) {
        return Vec::new();
    }

    all_rows(snapshot, changes)
}

pub(crate) fn system_current(snapshot: &Snapshot) -> Option<LocaleName> {
    snapshot.part::<CurrentSystemLocale>()?.0.clone()
}

pub fn system_queued(changes: &ChangeSet) -> Option<LocaleName> {
    changes.wish::<SystemLocales>(&Single).cloned()
}

/// The language the page shows: the queued one, else the current.
pub fn system_shown(snapshot: &Snapshot, changes: &ChangeSet) -> Option<LocaleName> {
    system_queued(changes).or_else(|| system_current(snapshot))
}

pub fn system_choices(snapshot: &Snapshot, changes: &ChangeSet) -> Vec<(LocaleName, LocaleWords)> {
    let names = snapshot.part::<LocaleNames>();

    wanted_locale_names(snapshot, changes)
        .into_iter()
        .map(|locale| {
            let name = names.and_then(|names| names.of(&locale));
            let words = (
                language(name).map(str::to_owned),
                territory(name).map(str::to_owned),
            );

            (locale, words)
        })
        .collect()
}

/// Queues installing or removing the language pack `package`, or takes
/// that back.
///
/// # Errors
///
/// [`Refusal::Package`] for a removal of an installed pack the package
/// rules refuse, or a pack that cannot go together with another change,
/// naming the package they name. [`Refusal::PackNotListed`] for a package
/// that is none of the listed packs.
pub fn toggle_pack(
    package: &PackageName,
    wish: Toggle,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refused<Refusal, Subject>> {
    let listed = packs_of(snapshot, changes)
        .is_some_and(|packs| packs.iter().any(|pack| pack.package == *package));

    if !listed {
        let subject = Subject::Package(package.clone());
        return Err(Refused::new(Refusal::PackNotListed, subject));
    }

    let installed = snapshot
        .part::<InstalledPackages>()
        .is_some_and(|installed| installed.0.contains(package));

    if !wish.is_on() && installed {
        queue::may_remove(package, changes, snapshot).map_err(package_rule)?;
    }

    let mut next = changes.clone();
    next.want::<Packages>(package.clone(), wish, snapshot);
    clash::commit(changes, next, snapshot).map_err(package_rule)
}

fn package_rule(refused: Refused<queue::Refusal, Subject>) -> Refused<Refusal, Subject> {
    Refused::new(Refusal::Package(refused.refusal), refused.subject)
}

/// Queues every pack `search` lists that is neither installed nor queued.
/// Returns how many.
pub fn add_missing_packs(search: &str, changes: &mut ChangeSet, snapshot: &Snapshot) -> usize {
    let rows = pack_rows(snapshot, changes);
    let missing: Vec<PackageName> = pack_pick(&rows, PackOrder::Package, search)
        .into_iter()
        .filter(|row| row.is_missing())
        .map(|row| row.pack.package.clone())
        .collect();

    for package in &missing {
        changes.want::<Packages>(package.clone(), Toggle::On, snapshot);
    }

    missing.len()
}

/// Drops the queued installs of language packs whose locale is no longer
/// wanted. `None` without the package lists.
pub(crate) fn drop_stranded_packs(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Option<Vec<Rejected>> {
    // toolbox-lint: allow(guard-without-reason) `recheck_packs` asks for both lists first, and a click ignores `None`.
    let offered = snapshot.part::<SyncPackages>()?;
    // toolbox-lint: allow(guard-without-reason) As the line above.
    let installed = snapshot.part::<InstalledPackages>()?;
    let every: BTreeSet<LocaleEntry> = super::known(snapshot).into_iter().collect();

    let kept: BTreeSet<PackageName> = packs_of(snapshot, changes)?
        .into_iter()
        .map(|pack| pack.package)
        .collect();

    let stranded: Vec<PackageName> = language_packs(&every, offered, installed)
        .into_iter()
        .map(|pack| pack.package)
        .filter(|package| !kept.contains(package))
        .filter(|package| changes.wish::<Packages>(package) == Some(&Toggle::On))
        .collect();

    let dropped = stranded.iter().map(|package| {
        let why = Why::text("changes-why-locale-unwanted", package.as_str());
        reject::<Packages>(changes, package, &Toggle::On, why)
    });

    Some(dropped.collect())
}

/// The guard of the queued packs: [`drop_stranded_packs`], and without the
/// package lists or the enabled locales every install that is a pack.
///
/// `None` before the first probe.
pub(crate) fn recheck_packs(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<Rejected>> {
    let installed = snapshot.part::<InstalledPackages>();
    let lists = snapshot.part::<SyncPackages>().and(installed);
    let lists = part_or_why(snapshot, lists, &[Probe::SyncPackages, Probe::Packages])?;
    let enabled = snapshot.part::<EnabledLocales>();
    let enabled = part_or_why(snapshot, enabled, &[Probe::EnabledLocales])?;

    let Err(why) = lists.and(enabled) else {
        return drop_stranded_packs(changes, snapshot);
    };

    let queued: BTreeSet<PackageName> = changes
        .queued::<Packages>()
        .into_iter()
        .filter(|(_, wish)| wish.is_on())
        .map(|(package, _)| package)
        .collect();

    // The installed programs still tell the packs without an infix.
    let known = installed.map_or_else(Vec::new, |installed| {
        language_packs(&super::known(snapshot), &SyncPackages(queued), installed)
    });

    Some(reject_refused::<Packages>(changes, |package, wish, _| {
        let is_pack =
            is_named_as_pack(package) || known.iter().any(|pack| pack.package == *package);

        (wish.is_on() && is_pack).then(|| why.clone())
    }))
}

fn packs_of(snapshot: &Snapshot, changes: &ChangeSet) -> Option<Vec<LanguagePack>> {
    let mut locales: Vec<LocaleEntry> = wanted_enabled(snapshot, changes).into_iter().collect();

    // A queued locale does not take over the packs of an enabled one.
    locales.sort_by_key(|entry| !is_enabled(entry, snapshot));

    Some(language_packs(
        &locales,
        snapshot.part::<SyncPackages>()?,
        snapshot.part::<InstalledPackages>()?,
    ))
}

/// Whether [`pack_rows`] can list the packs: it needs both package lists.
pub fn packs_known(snapshot: &Snapshot) -> bool {
    snapshot.part::<SyncPackages>().is_some() && snapshot.part::<InstalledPackages>().is_some()
}

/// Every language pack with its state, sorted by package.
pub fn pack_rows(snapshot: &Snapshot, changes: &ChangeSet) -> Vec<PackRow> {
    let Some(packs) = packs_of(snapshot, changes) else {
        return Vec::new();
    };

    let installed = snapshot.part::<InstalledPackages>();
    let names = snapshot.part::<LocaleNames>();

    packs
        .into_iter()
        .map(|pack| PackRow {
            name: names.and_then(|names| names.of(&pack.locale)).cloned(),
            installed: installed.is_some_and(|installed| installed.0.contains(&pack.package)),
            queued: changes.wish::<Packages>(&pack.package).copied(),
            pack,
        })
        .collect()
}

pub(super) fn language(name: Option<&LanguageName>) -> Option<&str> {
    name.map(|name| name.language.as_str())
        .filter(|text| !text.is_empty())
}

pub(super) fn territory(name: Option<&LanguageName>) -> Option<&str> {
    name.map(|name| name.territory.as_str())
        .filter(|text| !text.is_empty())
}

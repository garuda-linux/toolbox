mod packs;
#[cfg(test)]
mod tests;
pub mod view;

use core::iter;
use std::collections::BTreeSet;

pub use packs::{LanguagePack, PackOrder, PackRow, language_packs, pack_pick};
use toolbox_plan::{LocaleCategories, LocaleEntry, LocaleName, Toggle, is_builtin_locale};
use toolbox_state::locales::{
    CategoryLocales, CurrentSystemLocale, EnabledLocales, LanguageName, LocaleNames,
    SupportedLocales,
};
use toolbox_state::probes::Probe;

use crate::domains::{Locales, SystemLocales};
use crate::features::missing::{Wait, part_or_why, reject_all};
use crate::features::search::{Needle, Searchable};
use crate::features::{Rejected, Why, reject_refused};
use crate::{ChangeSet, Single, Snapshot};

const UTF8: &str = "UTF-8";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub search: String,
    pub utf8_only: bool,
    pub enabled_only: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocaleRow {
    pub entry: LocaleEntry,
    /// The entry as `/etc/locale.gen` writes it, made once with the row
    /// for the search.
    pub text: String,
    pub enabled: bool,
    pub queued: Option<Toggle>,
    pub name: Option<LanguageName>,
    /// It provides the system language the page shows, the queued one before
    /// the current one.
    pub system: bool,
}

impl LocaleRow {
    pub fn is_on(&self) -> bool {
        self.queued.map_or(self.enabled, Toggle::is_on)
    }

    /// What the list sorts by: the language and its territory, or the code
    /// of a locale without a name.
    fn shown_name(&self) -> (String, String) {
        self.name
            .as_ref()
            .filter(|name| !name.language.is_empty())
            .map_or_else(
                || (without_charset(self.entry.locale.as_str()), String::new()),
                |name| (name.language.to_lowercase(), name.territory.to_lowercase()),
            )
    }

    /// The character set when the code does not name it after its dot,
    /// as `de_DE` for ISO-8859-1 does not and `en_US.UTF-8` does.
    pub fn unnamed_charset(&self) -> Option<&str> {
        let locale = self.entry.locale.as_str();
        let code = locale.split_once('@').map_or(locale, |(code, _)| code);
        let charset = self.entry.charset.as_str();
        let named = code
            .split_once('.')
            .is_some_and(|(_, named)| named == charset);

        (!named).then_some(charset)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum Refusal {
    /// The locale of the system language stays enabled.
    SystemLocale,
    /// The locale of a regional format stays enabled. These `LC_*` lines
    /// of `locale.conf` use it.
    Category(LocaleCategories),
    /// At least one locale stays enabled.
    LastLocale,
    /// Only an enabled locale can become the system language.
    NotEnabled,
    /// `/etc/locale.conf` could not be read, so a locale the system uses
    /// could go unseen.
    SystemUnread,
    /// Only a pack the page lists is queued from it.
    PackNotListed,
    /// The rule every package removal meets, for a language pack.
    Package(crate::features::packages::queue::Refusal),
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            search: String::new(),
            utf8_only: true,
            enabled_only: false,
        }
    }
}

impl Searchable for LocaleRow {
    fn texts(&self) -> impl Iterator<Item = &str> {
        let names = self
            .name
            .as_ref()
            .map(|name| [name.language.as_str(), name.territory.as_str()]);

        iter::once(self.text.as_str()).chain(names.into_iter().flatten())
    }
}

pub fn wanted_enabled(snapshot: &Snapshot, changes: &ChangeSet) -> BTreeSet<LocaleEntry> {
    let kept = snapshot
        .part::<EnabledLocales>()
        .into_iter()
        .flat_map(|enabled| &enabled.0)
        .filter(|entry| changes.wish::<Locales>(entry) != Some(&Toggle::Off));

    let queued = changes
        .queued_iter::<Locales>()
        .filter(|(_, wish)| wish.is_on())
        .map(|(entry, _)| entry);

    kept.chain(queued).cloned().collect()
}

/// `sr_rs@latin` of `sr_RS.UTF-8@latin`, so the character sets of one
/// locale sort together.
fn without_charset(locale: &str) -> String {
    let (code, variant) = locale.split_once('@').unwrap_or((locale, ""));
    let code = code.split_once('.').map_or(code, |(code, _)| code);

    format!("{code}@{variant}").to_lowercase()
}

/// Every row, enabled locales first, then the rest, each group by its
/// language's name.
pub fn all_rows(snapshot: &Snapshot, changes: &ChangeSet) -> Vec<LocaleRow> {
    let system = view::system_shown(snapshot, changes);
    let names = snapshot.part::<LocaleNames>();

    let mut rows: Vec<LocaleRow> = known(snapshot)
        .into_iter()
        .map(|entry| LocaleRow {
            enabled: is_enabled(&entry, snapshot),
            queued: changes.wish::<Locales>(&entry).copied(),
            system: system.as_ref().is_some_and(|lang| entry.provides(lang)),
            name: names.and_then(|names| names.of(&entry.locale)).cloned(),
            text: entry.to_string(),
            entry,
        })
        .collect();

    rows.sort_by_cached_key(|row| {
        // Under one name the UTF-8 locale comes first, as most want it.
        let other = row.entry.charset.as_str() != UTF8;
        (!row.enabled, row.shown_name(), other, row.text.clone())
    });
    rows
}

pub fn pick<'rows>(rows: &'rows [LocaleRow], filter: &Filter) -> Vec<&'rows LocaleRow> {
    let needle = Needle::new(&filter.search);

    rows.iter()
        .filter(|row| lets_through(row, filter, &needle))
        .collect()
}

/// How many `rows` the search of `filter` finds with both chips off.
pub fn found(rows: &[LocaleRow], filter: &Filter) -> usize {
    let needle = Needle::new(&filter.search);
    rows.iter().filter(|row| needle.finds(*row)).count()
}

fn lets_through(row: &LocaleRow, filter: &Filter, needle: &Needle) -> bool {
    let on = row.is_on();

    (!filter.utf8_only || row.entry.charset.as_str() == UTF8 || row.enabled || on)
        && (!filter.enabled_only || row.enabled || on)
        && needle.finds(row)
}

/// # Errors
///
/// [`Refusal`] when switching it off would leave the system language or a
/// regional format without its locale, or no locale at all, or when what
/// the system uses could not be read.
pub fn toggle(
    entry: &LocaleEntry,
    wish: Toggle,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    if !wish.is_on() {
        if let Some(refusal) = refuses_off(entry, snapshot, changes) {
            return Err(refusal);
        }

        // Taking back a locale that is only queued removes nothing.
        if is_enabled(entry, snapshot) {
            changes.want::<Locales>(entry.clone(), Toggle::Off, snapshot);
        } else {
            changes.remove::<Locales>(entry);
        }

        // Its language packs would install for a locale that goes.
        view::drop_stranded_packs(changes, snapshot);
        return Ok(());
    }

    changes.want::<Locales>(entry.clone(), Toggle::On, snapshot);
    Ok(())
}

/// Takes back what needs a locale that `before` switched on and `changes`
/// does not any more: the system language and the language packs.
pub(super) fn follow(before: &ChangeSet, changes: &mut ChangeSet, snapshot: &Snapshot) {
    let any_left = before
        .queued_iter::<Locales>()
        .any(|(entry, wish)| wish.is_on() && changes.wish::<Locales>(entry).is_none());

    if !any_left {
        return;
    }

    let stranded = view::system_queued(changes)
        .is_some_and(|lang| !provided(&lang, &wanted_enabled(snapshot, changes)));

    if stranded {
        changes.remove::<SystemLocales>(&Single);
    }

    view::drop_stranded_packs(changes, snapshot);
}

/// Drops every queued switch-off and system language the page would refuse, and
/// each of them without the language of the system. Without the enabled locales
/// every change goes.
///
/// # Errors
///
/// [`Wait`] before the first probe.
pub(crate) fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Result<Vec<Rejected>, Wait> {
    let enabled = snapshot.part::<EnabledLocales>();
    if let Err(why) = part_or_why(snapshot, enabled, &[Probe::EnabledLocales])? {
        let mut dropped = reject_all::<Locales>(changes, &why);
        dropped.extend(reject_all::<SystemLocales>(changes, &why));
        return Ok(dropped);
    }

    let system = snapshot.part::<CurrentSystemLocale>();
    if let Err(why) = part_or_why(snapshot, system, &[Probe::SystemLocale])? {
        let mut dropped =
            reject_refused::<Locales>(changes, |_, wish, _| (!wish.is_on()).then(|| why.clone()));

        dropped.extend(reject_all::<SystemLocales>(changes, &why));
        return Ok(dropped);
    }

    let mut dropped = switch_offs(changes, snapshot);
    let languages = reject_refused::<SystemLocales>(changes, |_, language, changes| {
        let refusal = system_allowed(language, changes, snapshot).err()?;
        Some(Why::of(refusal, language.as_str()))
    });

    // The current language needs its locale again.
    if !languages.is_empty() {
        dropped.extend(languages);
        dropped.extend(switch_offs(changes, snapshot));
    }

    Ok(dropped)
}

fn switch_offs(changes: &mut ChangeSet, snapshot: &Snapshot) -> Vec<Rejected> {
    reject_refused::<Locales>(changes, |entry, wish, changes| {
        if wish.is_on() {
            return None;
        }

        let refusal = refuses_off(entry, snapshot, changes)?;
        let mut why = Why::of(refusal, entry.label());
        if let Refusal::Category(categories) = refusal {
            why.variables = Some(categories.to_string());
        }

        Some(why)
    })
}

fn refuses_off(entry: &LocaleEntry, snapshot: &Snapshot, changes: &ChangeSet) -> Option<Refusal> {
    if is_enabled(entry, snapshot) && view::system_unread(snapshot) {
        return Some(Refusal::SystemUnread);
    }

    let mut left = wanted_enabled(snapshot, changes);

    left.remove(entry);

    if view::system_shown(snapshot, changes)
        .is_some_and(|lang| entry.provides(&lang) && !provided(&lang, &left))
    {
        return Some(Refusal::SystemLocale);
    }

    let categories: LocaleCategories = snapshot
        .part::<CategoryLocales>()
        .into_iter()
        .flat_map(|used| &used.0)
        .filter(|(_, locale)| entry.provides(locale) && !provided(locale, &left))
        .map(|(category, _)| *category)
        .collect();

    if !categories.is_empty() {
        return Some(Refusal::Category(categories));
    }

    (is_enabled(entry, snapshot) && left.is_empty()).then_some(Refusal::LastLocale)
}

/// # Errors
///
/// [`Refusal::NotEnabled`] unless an enabled locale (or one queued to be
/// enabled) provides it, [`Refusal::SystemUnread`] while the file to
/// change could not be read.
pub fn choose_system(
    locale: LocaleName,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    system_allowed(&locale, changes, snapshot)?;
    changes.want::<SystemLocales>(Single, locale, snapshot);
    Ok(())
}

fn system_allowed(
    locale: &LocaleName,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    if view::system_unread(snapshot) {
        Err(Refusal::SystemUnread)
    } else if provided(locale, &wanted_enabled(snapshot, changes)) {
        Ok(())
    } else {
        Err(Refusal::NotEnabled)
    }
}

fn wanted_locale_names(snapshot: &Snapshot, changes: &ChangeSet) -> Vec<LocaleName> {
    let names: BTreeSet<LocaleName> = wanted_enabled(snapshot, changes)
        .into_iter()
        .map(|entry| entry.locale)
        .collect();

    names.into_iter().collect()
}

fn provided(lang: &LocaleName, enabled: &BTreeSet<LocaleEntry>) -> bool {
    is_builtin_locale(lang) || enabled.iter().any(|entry| entry.provides(lang))
}

fn is_enabled(entry: &LocaleEntry, snapshot: &Snapshot) -> bool {
    snapshot
        .part::<EnabledLocales>()
        .is_some_and(|enabled| enabled.0.contains(entry))
}

fn known(snapshot: &Snapshot) -> Vec<LocaleEntry> {
    let mut entries = snapshot
        .part::<SupportedLocales>()
        .map(|supported| supported.0.clone())
        .unwrap_or_default();

    if let Some(enabled) = snapshot.part::<EnabledLocales>() {
        let listed: BTreeSet<&LocaleEntry> = entries.iter().collect();
        let extra: Vec<LocaleEntry> = enabled
            .0
            .iter()
            .filter(|entry| !listed.contains(entry))
            .cloned()
            .collect();

        entries.extend(extra);
    }

    entries
}

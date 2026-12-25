//! Language packs: packages named after a program plus a language, such as
//! `firefox-i18n-de`. The language ending is cut from the end of the name,
//! since `firefox-developer-edition-i18n-de` has `-de` in its middle too. A
//! name without one of the `INFIXES`, such as `hunspell-de`, counts too.

use core::cmp::Ordering;
use std::collections::HashMap;

use toolbox_plan::{LocaleEntry, LocaleName, PackageName, Toggle};
use toolbox_state::locales::LanguageName;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use crate::features::search::Needle;

const INFIXES: [&str; 5] = ["-i18n", "-l10n", "-help", "-spell", "-lang"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguagePack {
    pub package: PackageName,
    pub base: PackageName,
    /// The first locale the pack fits, enabled ones before queued ones.
    pub locale: LocaleName,
}

/// What the list of packs is ordered by. Ties fall back to the package.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PackOrder {
    #[default]
    Package,
    Program,
    /// The language name, the locale code where glibc has no name.
    Language,
    Selected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackRow {
    pub pack: LanguagePack,
    pub name: Option<LanguageName>,
    pub installed: bool,
    pub queued: Option<Toggle>,
}

impl PackRow {
    pub fn is_on(&self) -> bool {
        self.queued.map_or(self.installed, Toggle::is_on)
    }

    /// `None` where the system names no language for the locale.
    pub fn language(&self) -> Option<&str> {
        super::view::language(self.name.as_ref())
    }

    /// `None` where the language has no territory.
    pub fn territory(&self) -> Option<&str> {
        super::view::territory(self.name.as_ref())
    }

    /// Neither installed nor queued: what Queue All Missing queues.
    pub const fn is_missing(&self) -> bool {
        !self.installed && self.queued.is_none()
    }

    fn found_by(&self, needle: &Needle) -> bool {
        let named = self
            .name
            .as_ref()
            .is_some_and(|name| needle.is_in(&name.language) || needle.is_in(&name.territory));

        named
            || needle.is_in(self.pack.package.as_str())
            || needle.is_in(self.pack.base.as_str())
            || needle.is_in(self.pack.locale.as_str())
    }

    fn sort_language(&self) -> String {
        self.name.as_ref().map_or_else(
            || self.pack.locale.as_str().to_lowercase(),
            |name| name.language.to_lowercase(),
        )
    }
}

/// The packs for `locales`, sorted by package. The first locale that fits
/// a pack names it. A locale without a territory (`C`, `eo`) has none.
pub fn language_packs<'a>(
    locales: impl IntoIterator<Item = &'a LocaleEntry>,
    offered: &SyncPackages,
    installed: &InstalledPackages,
) -> Vec<LanguagePack> {
    // Each ending names the locales that have it, by their place in
    // `locales` and the place of the ending among theirs: the first
    // locale wins a package, and its first ending that leaves a program.
    let mut by_ending: HashMap<String, Vec<(usize, usize, &LocaleName)>> = HashMap::new();

    for (place, entry) in locales.into_iter().enumerate() {
        for (rank, ending) in endings(&entry.locale).into_iter().flatten().enumerate() {
            by_ending
                .entry(ending)
                .or_default()
                .push((place, rank, &entry.locale));
        }
    }

    offered
        .0
        .iter()
        .filter_map(|package| {
            let name = package.as_str().to_ascii_lowercase();
            let mut fits: Vec<(usize, usize, &LocaleName, &str)> = name
                .match_indices('-')
                .filter_map(|(cut, _)| {
                    let (stem, ending) = name.split_at(cut);
                    let having = by_ending.get(ending)?;

                    Some(
                        having
                            .iter()
                            .map(move |&(place, rank, locale)| (place, rank, locale, stem)),
                    )
                })
                .flatten()
                .collect();

            fits.sort_unstable_by_key(|&(place, rank, _, _)| (place, rank));

            let (locale, base) = fits
                .into_iter()
                .find_map(|(_, _, locale, stem)| Some((locale, base(stem, installed)?)))?;

            Some(LanguagePack {
                package: package.clone(),
                base,
                locale: locale.clone(),
            })
        })
        .collect()
}

/// The name endings of a locale's packs, the territory forms first:
/// `-de_de`, `-de-de`, `-de`. Package names are compared in lower case.
fn endings(locale: &LocaleName) -> Option<[String; 3]> {
    let name = locale.as_str().to_ascii_lowercase();
    let plain = name.split(['.', '@']).next().unwrap_or_default();
    let (language, territory) = plain.split_once('_')?;

    Some([
        format!("-{language}_{territory}"),
        format!("-{language}-{territory}"),
        format!("-{language}"),
    ])
}

fn base(stem: &str, installed: &InstalledPackages) -> Option<PackageName> {
    let shorter = INFIXES
        .iter()
        .find_map(|infix| stem.strip_suffix(infix))
        .into_iter();

    core::iter::once(stem)
        .chain(shorter)
        .filter_map(|candidate| PackageName::new(candidate).ok())
        .find(|candidate| installed.0.contains(candidate))
}

/// Whether the name alone tells a pack, where no list of the installed
/// programs does.
pub(super) fn is_named_as_pack(package: &PackageName) -> bool {
    INFIXES
        .iter()
        .any(|infix| package.as_str().contains(&format!("{infix}-")))
}

fn compare(left: &PackRow, right: &PackRow, order: PackOrder) -> Ordering {
    let first = match order {
        PackOrder::Package => Ordering::Equal,
        PackOrder::Program => left.pack.base.cmp(&right.pack.base),
        PackOrder::Language => left.sort_language().cmp(&right.sort_language()),
        PackOrder::Selected => right.is_on().cmp(&left.is_on()),
    };

    first.then_with(|| left.pack.package.cmp(&right.pack.package))
}

/// The rows `search` finds, in `order`: in the package, the program, the
/// locale, or the language and country names.
pub fn pack_pick<'rows>(
    rows: &'rows [PackRow],
    order: PackOrder,
    search: &str,
) -> Vec<&'rows PackRow> {
    let needle = Needle::new(search);
    let mut found: Vec<&PackRow> = rows.iter().filter(|row| row.found_by(&needle)).collect();

    found.sort_by(|left, right| compare(left, right, order));
    found
}

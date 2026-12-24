//! Language packs: a package of a program and a language shows for an
//! enabled locale of that language while the program is installed.

use std::collections::{BTreeMap, BTreeSet};

use toolbox_plan::{LocaleEntry, PackageName};
use toolbox_state::locales::parse_supported;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::super::{LanguageName, LanguagePack, PackOrder, PackRow, language_packs, pack_pick};
use super::entries;
use crate::test_support::packages;

#[test]
fn packs_fit_the_language_and_an_installed_program() {
    let offered = SyncPackages(packages(&[
        "firefox-developer-edition-i18n-de",
        "firefox-i18n-de",
        "firefox-i18n-en-gb",
        "firefox-i18n-en-us",
        "firefox-i18n-pt-br",
        "gimp-help-de",
        "hunspell-de",
        "hunspell-en_us",
        "libreoffice-fresh-de",
        "libreoffice-still-de",
        "man-pages-de",
        "thunderbird-i18n-de",
        "xorg-xmode",
    ]));

    let installed = InstalledPackages(packages(&[
        "firefox",
        "firefox-developer-edition",
        "gimp",
        "hunspell",
        "hunspell-de",
        "libreoffice-fresh",
        "xorg-xmo",
    ]));

    let packs = language_packs(
        &entries(&[
            "de_DE.UTF-8 UTF-8",
            "de_AT.UTF-8 UTF-8",
            "en_US.UTF-8 UTF-8",
            "C.UTF-8 UTF-8",
        ]),
        &offered,
        &installed,
    );

    let shown: Vec<(&str, &str, &str)> = packs
        .iter()
        .map(|pack| {
            (
                pack.package.as_str(),
                pack.base.as_str(),
                pack.locale.as_str(),
            )
        })
        .collect();

    assert_eq!(
        shown,
        [
            (
                "firefox-developer-edition-i18n-de",
                "firefox-developer-edition",
                "de_AT.UTF-8"
            ),
            ("firefox-i18n-de", "firefox", "de_AT.UTF-8"),
            ("firefox-i18n-en-us", "firefox", "en_US.UTF-8"),
            ("gimp-help-de", "gimp", "de_AT.UTF-8"),
            ("hunspell-de", "hunspell", "de_AT.UTF-8"),
            ("hunspell-en_us", "hunspell", "en_US.UTF-8"),
            ("libreoffice-fresh-de", "libreoffice-fresh", "de_AT.UTF-8"),
        ]
    );
}

#[test]
fn no_enabled_locale_or_no_repository_gives_no_packs() {
    let offered = SyncPackages(packages(&["hunspell-de"]));
    let installed = InstalledPackages(packages(&["hunspell"]));

    assert_eq!(language_packs(&BTreeSet::new(), &offered, &installed), []);
    assert_eq!(
        language_packs(
            &entries(&["de_DE.UTF-8 UTF-8"]),
            &SyncPackages::default(),
            &installed
        ),
        []
    );
}

fn pack_row(package: &str, base: &str, code: &str, language: &str, territory: &str) -> PackRow {
    PackRow {
        pack: LanguagePack {
            package: crate::test_support::package(package),
            base: crate::test_support::package(base),
            locale: crate::test_support::locale(code),
        },
        name: Some(LanguageName {
            language: language.to_owned(),
            territory: territory.to_owned(),
        }),
        installed: false,
        queued: None,
    }
}

#[test]
fn the_pack_search_finds_package_program_language_and_country() {
    let rows = [
        pack_row(
            "firefox-i18n-de",
            "firefox",
            "de_DE.UTF-8",
            "German",
            "Germany",
        ),
        pack_row(
            "hunspell-en_us",
            "hunspell",
            "en_US.UTF-8",
            "American English",
            "United States",
        ),
    ];

    let found = |search| -> Vec<&str> {
        pack_pick(&rows, PackOrder::Package, search)
            .into_iter()
            .map(|row| row.pack.package.as_str())
            .collect()
    };

    assert_eq!(found(""), ["firefox-i18n-de", "hunspell-en_us"]);
    assert_eq!(found("HUNSPELL"), ["hunspell-en_us"]);
    assert_eq!(found("firefox"), ["firefox-i18n-de"]);
    assert_eq!(found("german"), ["firefox-i18n-de"]);
    assert_eq!(found("united"), ["hunspell-en_us"]);
    assert_eq!(found("de_de"), ["firefox-i18n-de"]);
    assert_eq!(found("klingon"), [""; 0]);
}

/// Every locale of the Lima VM's `SUPPORTED`, and packs of several
/// programs for each of its languages and territories, in the forms the
/// endings take, upper case too.
#[test]
fn packs_of_every_supported_locale_match_one_by_one() {
    let locales: BTreeSet<LocaleEntry> = parse_supported(super::SUPPORTED).into_iter().collect();

    let mut offered = vec!["xorg-xmode".to_owned(), "firefox-i18n-".to_owned()];
    for entry in &locales {
        let plain = entry.locale.as_str().split(['.', '@']).next().unwrap();
        let Some((language, territory)) = plain.split_once('_') else {
            continue;
        };

        let (lower, upper) = (territory.to_lowercase(), territory.to_uppercase());
        offered.extend([
            format!("firefox-i18n-{language}-{lower}"),
            format!("firefox-developer-edition-i18n-{language}"),
            format!("hunspell-{language}_{lower}"),
            format!("Hunspell-{language}_{upper}"),
            format!("man-pages-{language}"),
            format!("libreoffice-fresh-{language}"),
            format!("gimp-help-{language}-{lower}"),
            format!("aspell-{language}"),
            format!("unknown-{language}-{lower}"),
        ]);
    }

    let offered = SyncPackages(
        offered
            .iter()
            .filter_map(|name| PackageName::new(name.as_str()).ok())
            .collect(),
    );

    let installed = InstalledPackages(packages(&[
        "firefox",
        "firefox-developer-edition",
        "gimp",
        "hunspell",
        "libreoffice-fresh",
        "man-pages",
        "xorg-xmo",
    ]));

    let packs = language_packs(&locales, &offered, &installed);

    assert!(packs.len() > 1000, "{}", packs.len());
    assert_eq!(packs, one_by_one(&locales, &offered, &installed));
}

/// The plain way to match, to compare with: every locale in turn against every
/// package.
fn one_by_one(
    locales: &BTreeSet<LocaleEntry>,
    offered: &SyncPackages,
    installed: &InstalledPackages,
) -> Vec<LanguagePack> {
    let mut packs: BTreeMap<PackageName, LanguagePack> = BTreeMap::new();

    for entry in locales {
        let name = entry.locale.as_str().to_ascii_lowercase();
        let plain = name.split(['.', '@']).next().unwrap_or_default();
        let Some((language, territory)) = plain.split_once('_') else {
            continue;
        };

        let endings = [
            format!("-{language}_{territory}"),
            format!("-{language}-{territory}"),
            format!("-{language}"),
        ];

        for package in &offered.0 {
            let lowered = package.as_str().to_ascii_lowercase();
            if packs.contains_key(package) {
                continue;
            }

            let base = endings
                .iter()
                .filter_map(|ending| lowered.strip_suffix(ending.as_str()))
                .find_map(|stem| {
                    let shorter = ["-i18n", "-l10n", "-help", "-spell", "-lang"]
                        .iter()
                        .find_map(|infix| stem.strip_suffix(infix));

                    core::iter::once(stem)
                        .chain(shorter)
                        .filter_map(|candidate| PackageName::new(candidate).ok())
                        .find(|candidate| installed.0.contains(candidate))
                });

            if let Some(base) = base {
                packs.insert(
                    package.clone(),
                    LanguagePack {
                        package: package.clone(),
                        base,
                        locale: entry.locale.clone(),
                    },
                );
            }
        }
    }

    packs.into_values().collect()
}

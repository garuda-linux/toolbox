mod packs;

use std::collections::{BTreeMap, BTreeSet};

use toolbox_plan::{LocaleName, PackageName, Toggle};
use toolbox_state::locales::{
    CurrentSystemLocale, EnabledLocales, LanguageName, LocaleNames, SupportedLocales,
    parse_supported,
};
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::{
    LocaleRow, LocaleWords, add_missing_packs, drop_stranded_packs, locales as all_locales,
    locales_known, pack_rows, packs_known, system_choices, system_current, system_queued,
    system_shown, toggle_pack,
};
use crate::domains::{Locales, Packages, SystemLocales};
use crate::features::Refused;
use crate::features::locales::tests::supported;
use crate::features::locales::{Filter, PackOrder, Refusal, pack_pick, pick, toggle};
use crate::features::toggles::Subject;
use crate::test_support::{count, locale, locale_entry, package, packages};
use crate::{ChangeSet, Single, Snapshot};

/// What the page reads of a pack row.
#[derive(Debug, PartialEq, Eq)]
struct LanguagePackRow {
    pack: PackageName,
    base: PackageName,
    locale_code: LocaleName,
    language: Option<String>,
    territory: Option<String>,
    installed: bool,
    on: bool,
    queued: Option<Toggle>,
}

fn locales(snapshot: &Snapshot, changes: &ChangeSet, filter: &Filter) -> Vec<LocaleRow> {
    let rows = all_locales(snapshot, changes);

    pick(&rows, filter).into_iter().cloned().collect()
}

fn packs(snapshot: &Snapshot, changes: &ChangeSet, order: PackOrder) -> Vec<LanguagePackRow> {
    let rows = pack_rows(snapshot, changes);

    pack_pick(&rows, order, "")
        .into_iter()
        .map(|row| LanguagePackRow {
            pack: row.pack.package.clone(),
            base: row.pack.base.clone(),
            locale_code: row.pack.locale.clone(),
            language: row.language().map(str::to_owned),
            territory: row.territory().map(str::to_owned),
            installed: row.installed,
            on: row.is_on(),
            queued: row.queued,
        })
        .collect()
}

fn packs_missing(snapshot: &Snapshot, changes: &ChangeSet) -> usize {
    pack_rows(snapshot, changes)
        .iter()
        .filter(|row| row.is_missing())
        .count()
}

fn snapshot() -> Snapshot {
    let mut snapshot = Snapshot::default();

    snapshot.insert(SupportedLocales(parse_supported(&supported())));
    snapshot.insert(EnabledLocales(BTreeSet::from([locale_entry(
        "en_US.UTF-8 UTF-8",
    )])));
    snapshot.insert(CurrentSystemLocale(Some(locale("en_US.UTF-8"))));
    snapshot.insert(LocaleNames(BTreeMap::from([(
        "en_US".to_owned(),
        LanguageName {
            language: "American English".to_owned(),
            territory: "United States".to_owned(),
        },
    )])));
    snapshot.insert(SyncPackages(packages(&[
        "firefox-i18n-de",
        "firefox-i18n-en-us",
        "hunspell-en_us",
    ])));
    snapshot.insert(InstalledPackages(packages(&[
        "firefox",
        "hunspell",
        "hunspell-en_us",
    ])));
    snapshot
}

#[test]
fn a_system_without_generated_locales_is_unknown() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(CurrentSystemLocale(Some(locale("en_US.UTF-8"))));
    let changes = ChangeSet::default();

    assert!(!locales_known(&snapshot));
    assert_eq!(
        locales(&snapshot, &changes, &Filter::default()),
        Vec::<LocaleRow>::new()
    );
    assert_eq!(
        system_current(&snapshot).as_ref().map(LocaleName::as_str),
        Some("en_US.UTF-8")
    );
    assert_eq!(system_queued(&changes), None);
    assert_eq!(
        system_choices(&snapshot, &changes),
        Vec::<(LocaleName, LocaleWords)>::new()
    );
    assert!(!packs_known(&snapshot));
    assert_eq!(packs_missing(&snapshot, &changes), 0);
    assert_eq!(
        packs(&snapshot, &changes, PackOrder::Package),
        Vec::<LanguagePackRow>::new()
    );
}

#[test]
fn rows_show_the_state_and_the_queued_wish() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    changes.want::<Locales>(locale_entry("de_DE.UTF-8 UTF-8"), Toggle::On, &snapshot);

    assert!(locales_known(&snapshot));
    let rows = locales(&snapshot, &changes, &Filter::default());
    let codes: Vec<&str> = rows.iter().map(|row| row.entry.locale.as_str()).collect();

    assert_eq!(
        codes,
        [
            "en_US.UTF-8",
            "de_DE.UTF-8",
            "en_GB.UTF-8",
            "sr_RS",
            "sr_RS@latin"
        ]
    );

    let english = &rows[0];
    assert_eq!(english.entry.charset.as_str(), "UTF-8");
    assert_eq!(
        english.name.as_ref().map(|name| name.language.as_str()),
        Some("American English")
    );
    assert_eq!(
        (english.enabled, english.is_on(), english.system),
        (true, true, true)
    );
    assert_eq!(english.queued, None);

    let german = &rows[1];
    assert_eq!(german.name, None);
    assert_eq!(
        (german.enabled, german.is_on(), german.system),
        (false, true, false)
    );
    assert_eq!(german.queued, Some(Toggle::On));
}

#[test]
fn the_system_language_offers_enabled_and_queued_locales() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    changes.want::<Locales>(locale_entry("de_DE.UTF-8 UTF-8"), Toggle::On, &snapshot);
    changes.want::<SystemLocales>(Single, locale("de_DE.UTF-8"), &snapshot);

    assert_eq!(
        system_current(&snapshot).as_ref().map(LocaleName::as_str),
        Some("en_US.UTF-8")
    );
    assert_eq!(
        system_queued(&changes).as_ref().map(LocaleName::as_str),
        Some("de_DE.UTF-8")
    );
    assert_eq!(
        system_shown(&snapshot, &changes)
            .as_ref()
            .map(LocaleName::as_str),
        Some("de_DE.UTF-8"),
        "the queued language wins"
    );
    assert_eq!(
        system_shown(&snapshot, &ChangeSet::default())
            .as_ref()
            .map(LocaleName::as_str),
        Some("en_US.UTF-8"),
        "without a queued language the current one shows"
    );
    assert_eq!(
        system_choices(&snapshot, &changes)
            .iter()
            .map(|(locale, _)| locale.as_str())
            .collect::<Vec<_>>(),
        ["de_DE.UTF-8", "en_US.UTF-8"]
    );
}

#[test]
fn packs_follow_the_enabled_locales_and_count_what_is_missing() {
    let snapshot = snapshot();
    let changes = ChangeSet::default();

    assert!(packs_known(&snapshot));
    assert_eq!(packs_missing(&snapshot, &changes), 1);
    assert_eq!(
        packs(&snapshot, &changes, PackOrder::Package),
        [
            LanguagePackRow {
                pack: package("firefox-i18n-en-us"),
                base: package("firefox"),
                locale_code: locale("en_US.UTF-8"),
                language: Some("American English".to_owned()),
                territory: Some("United States".to_owned()),
                installed: false,
                on: false,
                queued: None,
            },
            LanguagePackRow {
                pack: package("hunspell-en_us"),
                base: package("hunspell"),
                locale_code: locale("en_US.UTF-8"),
                language: Some("American English".to_owned()),
                territory: Some("United States".to_owned()),
                installed: true,
                on: true,
                queued: None,
            },
        ]
    );

    let mut queued = ChangeSet::default();
    queued.want::<Locales>(locale_entry("de_DE.UTF-8 UTF-8"), Toggle::On, &snapshot);
    queued.want::<Packages>(package("firefox-i18n-en-us"), Toggle::On, &snapshot);

    let listed = packs(&snapshot, &queued, PackOrder::Package);

    assert_eq!(packs_missing(&snapshot, &queued), 1);
    assert_eq!(listed[0].pack.as_str(), "firefox-i18n-de");
    assert_eq!(listed[1].queued, Some(Toggle::On));
    assert!(listed[1].on);
}

#[test]
fn the_pack_order_is_followed() {
    let snapshot = snapshot();
    let changes = ChangeSet::default();
    let listed = packs(&snapshot, &changes, PackOrder::Selected);

    assert_eq!(listed[0].pack.as_str(), "hunspell-en_us");
    assert_eq!(listed[1].pack.as_str(), "firefox-i18n-en-us");
}

#[test]
fn the_search_finds_a_locale_by_its_language_name() {
    let filter = Filter {
        search: "american".to_owned(),
        ..Filter::default()
    };

    let listed = locales(&snapshot(), &ChangeSet::default(), &filter);

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].entry.locale.as_str(), "en_US.UTF-8");
}

#[test]
fn every_system_choice_carries_its_language_where_one_is_known() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    changes.want::<Locales>(locale_entry("de_DE.UTF-8 UTF-8"), Toggle::On, &snapshot);

    assert_eq!(
        system_choices(&snapshot, &changes),
        [
            (locale("de_DE.UTF-8"), (None, None)),
            (
                locale("en_US.UTF-8"),
                (
                    Some("American English".to_owned()),
                    Some("United States".to_owned())
                )
            ),
        ]
    );
}

#[test]
fn a_pack_queued_for_removal_is_not_missing_and_queue_all_takes_only_missing_ones() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("hunspell-en_us"), Toggle::Off, &snapshot);

    assert_eq!(packs_missing(&snapshot, &changes), 1);
    assert_eq!(add_missing_packs("", &mut changes, &snapshot), 1);
    assert_eq!(packs_missing(&snapshot, &changes), 0);
    assert_eq!(
        changes.wish::<Packages>(&package("hunspell-en_us")),
        Some(&Toggle::Off)
    );
    assert_eq!(add_missing_packs("", &mut changes, &snapshot), 0);
}

#[test]
fn only_listed_packs_are_queued() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();

    assert_eq!(
        toggle_pack(&package("vim"), Toggle::On, &mut changes, &snapshot),
        Err(Refused::new(
            Refusal::PackNotListed,
            Subject::Package(package("vim"))
        ))
    );
    assert_eq!(
        toggle_pack(
            &package("firefox-i18n-en-us"),
            Toggle::On,
            &mut changes,
            &snapshot
        ),
        Ok(())
    );
    assert_eq!(
        changes.wish::<Packages>(&package("firefox-i18n-en-us")),
        Some(&Toggle::On)
    );
}

#[test]
fn a_locale_taken_back_takes_its_queued_packs_with_it() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    let german = locale_entry("de_DE.UTF-8 UTF-8");
    toggle(&german, Toggle::On, &mut changes, &snapshot).unwrap();
    assert_eq!(
        toggle_pack(
            &package("firefox-i18n-de"),
            Toggle::On,
            &mut changes,
            &snapshot
        ),
        Ok(())
    );
    assert_eq!(
        toggle_pack(
            &package("firefox-i18n-en-us"),
            Toggle::On,
            &mut changes,
            &snapshot
        ),
        Ok(())
    );

    toggle(&german, Toggle::Off, &mut changes, &snapshot).unwrap();

    assert_eq!(changes.wish::<Packages>(&package("firefox-i18n-de")), None);
    assert_eq!(
        changes.wish::<Packages>(&package("firefox-i18n-en-us")),
        Some(&Toggle::On),
        "the pack of a locale that stays keeps its install"
    );
}

#[test]
fn a_restored_queue_loses_the_packs_of_locales_it_no_longer_has() {
    let snapshot = snapshot();
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("firefox-i18n-de"), Toggle::On, &snapshot);
    changes.want::<Packages>(package("firefox-i18n-en-us"), Toggle::On, &snapshot);

    assert_eq!(count(drop_stranded_packs(&mut changes, &snapshot)), Some(1));
    assert_eq!(changes.wish::<Packages>(&package("firefox-i18n-de")), None);
    assert_eq!(
        drop_stranded_packs(&mut changes, &Snapshot::default()),
        None,
        "without the package lists nothing is checked"
    );
}

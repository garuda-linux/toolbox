//! A locale that a `LC_*` line of `locale.conf` uses stays enabled, as the
//! one of `LANG` does.

use toolbox_plan::testing::locales::{INSTALLED_LOCALE_CONF, LOCALE_CONF};
use toolbox_plan::{LocaleCategories, LocaleCategory, Toggle, category_locales, system_lang};
use toolbox_state::locales::{CategoryLocales, CurrentSystemLocale};

use super::{entries, snapshot};
use crate::features::locales::{Refusal, toggle};
use crate::test_support::locale_entry;
use crate::{ChangeSet, Snapshot};

const ENABLED: [&str; 2] = ["en_GB.UTF-8 UTF-8", "de_DE.UTF-8 UTF-8"];

fn with_conf(config: &str) -> Snapshot {
    let mut snapshot = snapshot(&ENABLED, None);
    snapshot.insert(CurrentSystemLocale(system_lang(config)));
    snapshot.insert(CategoryLocales(category_locales(config)));
    snapshot
}

fn switch_off(line: &str, snapshot: &Snapshot) -> Result<(), Refusal> {
    toggle(
        &locale_entry(line),
        Toggle::Off,
        &mut ChangeSet::default(),
        snapshot,
    )
}

#[test]
fn a_locale_the_regional_formats_use_stays_and_the_refusal_names_them() {
    let snapshot = with_conf(INSTALLED_LOCALE_CONF);

    let Err(Refusal::Category(categories)) = switch_off("de_DE.UTF-8 UTF-8", &snapshot) else {
        panic!("de_DE.UTF-8 is switched off while LC_TIME uses it");
    };

    assert_eq!(
        categories.to_string(),
        "LC_NUMERIC, LC_TIME, LC_MONETARY, LC_PAPER, LC_NAME, LC_ADDRESS, LC_TELEPHONE, \
         LC_MEASUREMENT, LC_IDENTIFICATION"
    );
    assert_eq!(
        switch_off("en_GB.UTF-8 UTF-8", &snapshot),
        Err(Refusal::SystemLocale)
    );
}

/// Edit: every `LC_*` line of the capture but `LC_TIME` is taken out.
#[test]
fn one_category_is_enough_and_is_the_one_named() {
    let only_time: String = INSTALLED_LOCALE_CONF
        .lines()
        .filter(|line| line.starts_with("LANG=") || line.starts_with("LC_TIME="))
        .flat_map(|line| [line, "\n"])
        .collect();

    assert_eq!(
        switch_off("de_DE.UTF-8 UTF-8", &with_conf(&only_time)),
        Err(Refusal::Category(LocaleCategories::from_iter([
            LocaleCategory::Time
        ])))
    );
}

#[test]
fn a_locale_no_line_uses_may_go() {
    let mut snapshot = with_conf(LOCALE_CONF);
    snapshot.insert(toolbox_state::locales::EnabledLocales(entries(&[
        "en_US.UTF-8 UTF-8",
        "de_DE.UTF-8 UTF-8",
    ])));

    assert_eq!(switch_off("de_DE.UTF-8 UTF-8", &snapshot), Ok(()));
}

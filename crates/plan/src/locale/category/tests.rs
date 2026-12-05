use std::collections::BTreeMap;

use super::{LocaleCategories, LocaleCategory, category_locales};
use crate::LocaleName;
use crate::testing::locales::{INSTALLED_LOCALE_CONF, LOCALE_CONF};

fn locale(name: &str) -> LocaleName {
    LocaleName::new(name).unwrap()
}

#[test]
fn every_lc_line_of_the_installed_capture_names_its_locale() {
    let german = locale("de_DE.UTF-8");
    let expected: BTreeMap<LocaleCategory, LocaleName> = [
        LocaleCategory::Address,
        LocaleCategory::Identification,
        LocaleCategory::Measurement,
        LocaleCategory::Monetary,
        LocaleCategory::Name,
        LocaleCategory::Numeric,
        LocaleCategory::Paper,
        LocaleCategory::Telephone,
        LocaleCategory::Time,
    ]
    .into_iter()
    .map(|category| (category, german.clone()))
    .collect();

    assert_eq!(category_locales(INSTALLED_LOCALE_CONF), expected);
}

#[test]
fn a_file_with_lang_alone_names_no_category() {
    assert!(category_locales(LOCALE_CONF).is_empty());
}

/// Edit: the capture's `LC_TIME` is set again further down, quoted, a
/// comment and `LANGUAGE` are added, and `LC_PAPER` holds no locale name.
#[test]
fn the_last_assignment_counts_and_other_lines_are_left_out() {
    let text = format!(
        "{}#LC_NUMERIC=fr_FR.UTF-8\nLANGUAGE=de:en\nLC_TIME=\"en_DK.UTF-8\"\n",
        INSTALLED_LOCALE_CONF.replace("LC_PAPER=de_DE.UTF-8", "LC_PAPER=de DE")
    );

    let read = category_locales(&text);

    assert_eq!(
        read.get(&LocaleCategory::Time),
        Some(&locale("en_DK.UTF-8"))
    );
    assert_eq!(
        read.get(&LocaleCategory::Numeric),
        Some(&locale("de_DE.UTF-8"))
    );
    assert_eq!(read.get(&LocaleCategory::Paper), None);
}

#[test]
fn a_set_of_categories_names_them_as_the_file_does() {
    let mut categories = LocaleCategories::default();
    assert!(categories.is_empty());

    categories.insert(LocaleCategory::Time);
    categories.insert(LocaleCategory::Address);
    categories.insert(LocaleCategory::Time);

    assert_eq!(categories.to_string(), "LC_TIME, LC_ADDRESS");
}

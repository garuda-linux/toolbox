use toolbox_state::Snapshot;
use toolbox_state::locales::{
    EnabledLocales, LanguageName, LocaleNames, SupportedLocales, parse_supported,
};

use super::super::locales;

/// Albanian comes before German by name, `sq_AL` after `de_DE` by code.
#[test]
fn locales_are_listed_by_code_as_the_listing_shows_no_names() {
    let named = |language: &str| LanguageName {
        language: language.to_owned(),
        territory: String::new(),
    };

    let mut snapshot = Snapshot::default();
    snapshot.insert(SupportedLocales(parse_supported(
        "sq_AL.UTF-8 UTF-8\nde_DE.UTF-8 UTF-8\n",
    )));
    snapshot.insert(EnabledLocales::default());
    snapshot.insert(LocaleNames(
        [("sq_AL", "Albanian"), ("de_DE", "German")]
            .into_iter()
            .map(|(source, language)| (source.to_owned(), named(language)))
            .collect(),
    ));

    let rows = locales(&snapshot);
    let codes: Vec<&str> = rows.iter().map(|row| row.locale.as_str()).collect();

    assert_eq!(codes, ["de_DE.UTF-8", "sq_AL.UTF-8"]);
    assert_eq!(rows[1].name.as_deref(), Some("Albanian"));
}

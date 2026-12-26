use std::sync::{Arc, Barrier};
use std::thread;

use toolbox_plan::testing::env;

use super::{
    Arg, FALLBACK, available, decimal_in, language_from_env, size_in, text_in, text_with_in,
};

#[test]
fn each_language_writes_decimals_and_sizes_its_own_way() {
    let german = "de-DE".parse().unwrap();

    assert_eq!(decimal_in(&FALLBACK, "0.50"), "0.50");
    assert_eq!(decimal_in(&german, "0.50"), "0,50");
    assert_eq!(size_in(&FALLBACK, 37 << 20), "37.0 MiB");
    assert_eq!(size_in(&german, 37 << 20), "37,0 MiB");
    assert_eq!(size_in(&german, 1023), "1023 B");
}

#[test]
fn english_and_german_are_on_offer() {
    let codes: Vec<String> = available().iter().map(ToString::to_string).collect();

    assert!(codes.contains(&"en-US".to_owned()));
    assert!(codes.contains(&"de-DE".to_owned()));
}

#[test]
fn the_system_locale_picks_the_language() {
    assert_eq!(
        language_from_env(env(&[("LANG", "de_DE.UTF-8")])).to_string(),
        "de-DE"
    );
}

#[test]
fn another_region_of_a_language_on_offer_gets_that_language() {
    assert_eq!(
        language_from_env(env(&[("LANG", "de_AT.UTF-8")])).to_string(),
        "de-DE"
    );
}

#[test]
fn language_list_and_lc_variables_win_over_lang() {
    assert_eq!(
        language_from_env(env(&[
            ("LANG", "en_US.UTF-8"),
            ("LC_MESSAGES", "de_DE.UTF-8")
        ]))
        .to_string(),
        "de-DE"
    );
    assert_eq!(
        language_from_env(env(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "fr:de")])).to_string(),
        "de-DE"
    );
}

#[test]
fn unknown_or_c_locales_fall_back_to_english() {
    for lang in ["C", "POSIX", "", "fr_FR.UTF-8", "C.UTF-8"] {
        assert_eq!(
            language_from_env(env(&[("LANG", lang)])).to_string(),
            "en-US",
            "{lang}"
        );
    }
}

/// Threads that miss the cache at once still get the one copy that stays.
/// Ids no file has, so no other test of this process has asked for them.
#[test]
fn threads_that_ask_for_a_new_text_at_once_get_one_copy() {
    const THREADS: usize = 8;

    for round in 0_u8..20 {
        let id = format!("i18n-test-concurrent-{round}");
        let start = Arc::new(Barrier::new(THREADS));

        let addresses: Vec<usize> = core::iter::repeat_n((), THREADS)
            .map(|()| {
                let (id, start) = (id.clone(), Arc::clone(&start));
                thread::Builder::new()
                    .name("i18n-test".to_owned())
                    .spawn(move || {
                        start.wait();

                        text_in(&FALLBACK, &id).as_ptr().addr()
                    })
                    .unwrap()
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect();

        let cached = text_in(&FALLBACK, &id).as_ptr().addr();
        assert!(
            addresses.iter().all(|address| *address == cached),
            "round {round}"
        );
    }
}

#[test]
fn the_german_question_and_its_button_say_the_same_word() {
    let german = "de-DE".parse().unwrap();
    let many = [("count", Arg::from(3_usize))];
    let title = text_with_in(&german, "changes-remove-all-title", &many);
    let button = text_with_in(&german, "changes-remove-all", &many);

    let verb = |text: &str| text.split(' ').next_back().map(str::to_owned);
    assert_eq!(verb(&title), verb(&button), "{title}, {button}");
}

/// In the C locale gettext reads neither `LANGUAGE` nor a variable of less
/// weight.
#[test]
fn the_c_locale_wins_over_every_other_variable() {
    for variables in [
        &[("LC_ALL", "C"), ("LANGUAGE", "de")][..],
        &[("LC_ALL", "C"), ("LANG", "de_DE.UTF-8")],
        &[("LC_MESSAGES", "POSIX"), ("LANG", "de_DE.UTF-8")],
        &[("LANG", "C"), ("LANGUAGE", "de")],
        &[("LANGUAGE", "de")],
    ] {
        assert_eq!(
            language_from_env(env(variables)).to_string(),
            "en-US",
            "{variables:?}"
        );
    }

    let german = env(&[("LC_ALL", ""), ("LANG", "C.UTF-8"), ("LANGUAGE", "de")]);
    assert_eq!(language_from_env(german).to_string(), "de-DE");
}

/// "in App-Katalog" lacks the article a German page name takes, and which
/// one depends on the page.
#[test]
fn the_german_row_that_shows_all_names_the_page_without_an_article() {
    let german = "de-DE".parse().unwrap();
    let args = [
        ("count", Arg::from(14_usize)),
        ("page", Arg::from("App-Katalog")),
    ];

    assert_eq!(
        text_with_in(&german, "palette-show-all", &args),
        "Alle 14 auf der Seite „App-Katalog“ zeigen"
    );
}

/// `dcigettext.c` ends its search at such an entry.
#[test]
fn a_c_entry_ends_the_list_of_languages() {
    for languages in ["C:de", "POSIX:de", "C.UTF-8:de", "fr:C:de"] {
        let variables = [("LANG", "de_DE.UTF-8"), ("LANGUAGE", languages)];

        assert_eq!(
            language_from_env(env(&variables)).to_string(),
            "en-US",
            "{languages}"
        );
    }

    let german = env(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "de:C")]);
    assert_eq!(language_from_env(german).to_string(), "de-DE");
}

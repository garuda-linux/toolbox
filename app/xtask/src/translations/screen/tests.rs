use super::super::messages;
use super::{HiddenCharError, hidden, matches_english, screened};

const ENGLISH: &str = "greeting = Hello { $name }\nbye = Bye\n";

#[test]
fn bidi_and_zero_width_characters_are_found() {
    assert_eq!(hidden("Neu\u{202E}starten"), Some('\u{202E}'));
    assert_eq!(hidden("Neu\u{200B}starten"), Some('\u{200B}'));
    assert_eq!(hidden("Neu\u{7}starten"), Some('\u{7}'));
}

#[test]
fn the_line_and_paragraph_separators_and_the_arabic_mark_are_found() {
    for letter in ['\u{2028}', '\u{2029}', '\u{61C}'] {
        assert_eq!(hidden(&format!("Neu{letter}starten")), Some(letter));
    }
}

#[test]
fn plain_text_line_breaks_and_tabs_pass() {
    assert_eq!(hidden("Neu starten\n\tjetzt, äöü"), None);
}

#[test]
fn a_file_with_english_ids_and_placeables_matches() {
    let english = messages(ENGLISH).unwrap();

    matches_english("pages", &english, "greeting = Hallo { $name }\n").unwrap();
}

#[test]
fn a_foreign_id_does_not() {
    let english = messages(ENGLISH).unwrap();
    let error = matches_english("pages", &english, "other = Hallo\n").unwrap_err();

    assert_eq!(error.to_string(), "pages.ftl: other is no English message");
}

#[test]
fn a_hidden_character_names_its_code_point() {
    assert_eq!(screened("Neu starten"), Ok("Neu starten"));
    assert_eq!(
        screened("Neu\u{202E}starten"),
        Err(HiddenCharError('\u{202E}'))
    );
    assert_eq!(
        HiddenCharError('\u{202E}').to_string(),
        "holds the hidden character U+202E"
    );
}

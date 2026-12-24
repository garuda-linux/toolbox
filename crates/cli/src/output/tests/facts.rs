use super::PLAIN;

/// A wide character takes two columns of the terminal, so a name with one
/// needs one blank less to line its value up.
#[test]
fn facts_line_up_names_by_their_width_on_the_terminal() {
    let text = PLAIN.facts("Locale", &[("言語", "ja"), ("lang", "en")]);

    assert!(text.contains("言語  ja"), "{text}");
    assert!(text.contains("lang  en"), "{text}");
}

#[test]
fn a_hidden_character_of_the_title_is_dropped() {
    let text = PLAIN.facts("a\u{1b}[2Jb.mount", &[("state", "mounted")]);

    assert!(text.contains("a[2Jb.mount"), "{text:?}");
    assert!(!text.contains('\u{1b}'), "{text:?}");
}

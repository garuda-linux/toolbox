use super::PLAIN;

/// A wide character takes two columns of the terminal, so a name with one
/// needs one blank less to line its value up.
#[test]
fn facts_line_up_names_by_their_width_on_the_terminal() {
    let text = PLAIN.facts("Locale", &[("言語", "ja"), ("lang", "en")]);

    assert!(text.contains("言語  ja"), "{text}");
    assert!(text.contains("lang  en"), "{text}");
}

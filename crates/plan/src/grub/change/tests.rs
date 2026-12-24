use super::{ParametersChange, ParametersChangeError};
use crate::KernelParameters;

fn line(words: &str) -> KernelParameters {
    KernelParameters::parse(words).unwrap()
}

fn change(now: &str, wanted: &str) -> ParametersChange {
    ParametersChange::between(&line(now), &line(wanted))
}

#[test]
fn the_words_of_others_stay() {
    let adds = change("quiet splash", "quiet splash gt4a=1");
    let removes = change("quiet splash", "splash");

    assert_eq!(
        adds.on(Some(&line("quiet splash gt4b=1"))).unwrap(),
        line("quiet splash gt4b=1 gt4a=1")
    );
    assert_eq!(
        removes.on(Some(&line("quiet splash gt4b=1"))).unwrap(),
        line("splash gt4b=1")
    );
}

/// The kernel takes the last of several `console=`, so the order counts.
#[test]
fn a_word_that_moves_to_the_end_leaves_its_old_place() {
    let moved = change("loglevel=3 quiet", "quiet loglevel=3");

    assert_eq!(
        moved.on(Some(&line("loglevel=3 quiet gt4b=1"))).unwrap(),
        line("quiet gt4b=1 loglevel=3")
    );
}

#[test]
fn a_change_is_met_when_the_line_would_stay() {
    let both = change("quiet", "splash");

    assert!(both.is_met_by(Some(&line("splash gt4b=1"))));
    assert!(!both.is_met_by(Some(&line("quiet splash"))));
    assert!(!both.is_met_by(None));
}

#[test]
fn a_line_that_is_no_list_of_words_is_left_alone() {
    assert_eq!(
        change("", "splash").on(None),
        Err(ParametersChangeError::Custom)
    );
}

#[test]
fn a_bare_line_or_an_unknown_field_is_refused() {
    for text in [
        r#"["quiet","splash"]"#,
        r#"{"add":["splash"]}"#,
        r#"{"add":["splash"],"remove":[],"line":["quiet"]}"#,
    ] {
        assert!(
            serde_json::from_str::<ParametersChange>(text).is_err(),
            "{text}"
        );
    }
}

#[test]
fn the_words_survive_their_text() {
    let change = change("quiet", "splash");
    let text = serde_json::to_string(&change).unwrap();

    assert_eq!(text, r#"{"add":["splash"],"remove":["quiet"]}"#);
    assert_eq!(
        serde_json::from_str::<ParametersChange>(&text).unwrap(),
        change
    );
    assert_eq!(
        change,
        ParametersChange {
            add: line("splash"),
            remove: line("quiet"),
        }
    );
}

#[test]
fn the_shown_form_names_both_sides() {
    assert_eq!(
        change("quiet", "splash").to_string(),
        "with splash and without quiet"
    );
    assert_eq!(change("", "splash gt=1").to_string(), "with splash gt=1");
    assert_eq!(change("quiet", "").to_string(), "without quiet");
}

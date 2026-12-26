use super::{Answer, MAX_INPUT_BYTES, encode};

#[test]
fn the_longest_input_fits_an_answer_line_in_any_character() {
    for character in ['\u{1}', '"', '\\', 'x', '\u{7f}'] {
        let data = String::from(character).repeat(MAX_INPUT_BYTES);
        let line = encode(&Answer::Input { data }).unwrap();

        assert!(line.len() <= Answer::MAX_LINE_BYTES, "{character:?}");
    }
}

#[test]
fn a_logged_input_hides_what_was_typed() {
    let answer = Answer::Input {
        data: "hunter2".to_owned(),
    };

    assert!(!format!("{answer:?}").contains("hunter2"));
}

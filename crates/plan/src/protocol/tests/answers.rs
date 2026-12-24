use super::{Answer, MAX_INPUT_BYTES, encode};

#[test]
fn the_longest_input_fits_an_answer_line_in_any_character() {
    for character in ['\u{1}', '"', '\\', 'x', '\u{7f}'] {
        let data = String::from(character).repeat(MAX_INPUT_BYTES);
        let line = encode(&Answer::Input { data }).unwrap();

        assert!(line.len() <= Answer::MAX_LINE_BYTES, "{character:?}");
    }
}

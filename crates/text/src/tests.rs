use super::{
    OutsideText, Unit, counted, is_hidden, joined, plain, plain_up_to, size, size_parts, visible,
};

#[test]
fn a_count_takes_the_singular_for_one_alone() {
    let steps = |count| counted(count, "step", "steps");
    assert_eq!(
        [steps(0), steps(1), steps(2)],
        ["0 steps", "1 step", "2 steps"]
    );
}

#[test]
fn joined_items_have_a_comma_between_them() {
    assert_eq!(joined(&["fish", "vim"]), "fish, vim");
    assert_eq!(joined::<str>([]), "");
}

#[test]
fn small_sizes_stay_in_bytes() {
    assert_eq!(size(0), "0 B");
    assert_eq!(size(1023), "1023 B");
}

#[test]
fn a_size_comes_apart_into_its_number_and_its_unit() {
    assert_eq!(size_parts(1023), ("1023".to_owned(), Unit::Bytes));
    assert_eq!(size_parts(37 << 20), ("37.0".to_owned(), Unit::MiB));
}

#[test]
fn larger_sizes_take_one_decimal_in_the_largest_unit() {
    assert_eq!(size(1024), "1.0 KiB");
    assert_eq!(size(4 * 1024 * 1024 + 300 * 1024), "4.3 MiB");
    assert_eq!(size(200 * 1024 * 1024 * 1024), "200.0 GiB");
}

#[test]
fn a_size_that_rounds_up_to_1024_takes_the_next_unit() {
    assert_eq!(size(1_048_524), "1023.9 KiB");
    assert_eq!(size(1_048_525), "1.0 MiB");
    assert_eq!(size((1 << 20) - 1), "1.0 MiB");
    assert_eq!(size(u64::MAX), "16384.0 PiB");
}

#[test]
fn controls_and_escapes_are_hidden() {
    assert_eq!(plain("a\u{1b}[31mred\u{7}\tb"), "a[31mredb");
}

/// Each of these reorders, hides or breaks a line of text instead of
/// showing a character, so a name could look like another one.
#[test]
fn invisible_and_reordering_characters_are_hidden() {
    for character in [
        '\u{202e}',
        '\u{2066}',
        '\u{2069}',
        '\u{200e}',
        '\u{200f}',
        '\u{061c}',
        '\u{200b}',
        '\u{200c}',
        '\u{200d}',
        '\u{2060}',
        '\u{feff}',
        '\u{2028}',
        '\u{2029}',
        '\u{00ad}',
        '\u{180e}',
        '\u{2061}',
        '\u{2064}',
        '\u{206a}',
        '\u{206f}',
        '\u{115f}',
        '\u{1160}',
        '\u{3164}',
        '\u{ffa0}',
        '\u{fff9}',
        '\u{fffb}',
        '\u{e0001}',
        '\u{e0020}',
        '\u{e007f}',
    ] {
        assert!(is_hidden(character), "{:04x}", u32::from(character));
    }
}

#[test]
fn letters_of_any_script_stay() {
    assert_eq!(plain("pâte über ж 中文 😀"), "pâte über ж 中文 😀");
}

#[test]
fn plain_up_to_counts_visible_characters_only() {
    assert_eq!(plain_up_to("a\u{202e}bc\u{7}de", 3), "abc");
    assert_eq!(plain_up_to("äöüß", 2), "äö");
}

#[test]
fn visible_skips_the_hidden_characters() {
    assert_eq!(visible("x\u{200b}y\n").collect::<String>(), "xy");
}

#[test]
fn keep_lines_keeps_line_breaks_and_tabs() {
    assert_eq!(
        OutsideText::keep_lines("a\tb\r\n\u{1b}[1mc\u{202e}\n"),
        "a\tb\n[1mc\n"
    );
}

#[test]
fn outside_text_serializes_as_a_plain_string() {
    let text = plain("pkg\u{7}");

    assert_eq!(serde_json::to_string(&text).unwrap(), r#""pkg""#);
}

use super::{OutsideText, Unit, counted, is_hidden, joined, plain, plain_up_to, size, size_parts};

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
        '\u{34f}',
        '\u{17b4}',
        '\u{180b}',
        '\u{180f}',
        '\u{1bca0}',
        '\u{1d173}',
        '\u{fff0}',
        '\u{2065}',
        '\u{e0fff}',
        '\u{e0100}',
        '\u{e0101}',
        '\u{e01ef}',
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
fn keep_lines_keeps_line_breaks_and_tabs() {
    assert_eq!(
        OutsideText::keep_lines("a\tb\r\n\u{1b}[1mc\u{202e}\n"),
        "a\tb\n[1mc\n"
    );
}

#[test]
fn output_keeps_the_joiner_of_an_emoji_too() {
    assert_eq!(
        OutsideText::of_output("a\tb\r\n\u{1f468}\u{200d}\u{1f469} c\u{202e}\u{200b}\n"),
        "a\tb\n\u{1f468}\u{200d}\u{1f469} c\n"
    );
}

/// A family, a flag with its variation selector, a skin tone before a
/// joiner, and one with both.
#[test]
fn output_keeps_every_emoji_whole() {
    for emoji in [
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}",
        "\u{1f3f3}\u{fe0f}\u{200d}\u{1f308}",
        "\u{1f469}\u{1f3fd}\u{200d}\u{1f680}",
        "\u{1f575}\u{1f3fb}\u{200d}\u{2642}\u{fe0f}",
    ] {
        assert_eq!(OutsideText::of_output(emoji), emoji);
    }
}

#[test]
fn output_loses_a_joiner_that_joins_no_emoji() {
    for (text, cleaned) in [
        ("a\u{200d}b", "ab"),
        ("a\u{200d}\u{200d}b", "ab"),
        ("a\u{200b}\u{200d}b", "ab"),
        ("a\u{200d}\u{200b}\u{200d}b", "ab"),
        ("\u{e4}\u{200d}1", "\u{e4}1"),
        ("\u{200d}a\u{200d}", "a"),
        ("\u{200d}\u{1f468}\u{200d}", "\u{1f468}"),
        ("\u{1f468}\u{200d}a", "\u{1f468}a"),
        ("_\u{200d}-", "_-"),
        ("\u{1f468}\u{200d}\n\u{1f469}", "\u{1f468}\n\u{1f469}"),
    ] {
        assert_eq!(OutsideText::of_output(text), cleaned, "{text:?}");
    }
}

#[test]
fn output_keeps_a_variation_selector_only_in_an_emoji() {
    for (text, cleaned) in [
        (
            "\u{2764}\u{fe0f}\u{200d}\u{1f525}",
            "\u{2764}\u{fe0f}\u{200d}\u{1f525}",
        ),
        ("\u{2601}\u{fe0e}", "\u{2601}\u{fe0e}"),
        (
            "1\u{fe0f}\u{20e3} #\u{fe0f}\u{20e3}",
            "1\u{fe0f}\u{20e3} #\u{fe0f}\u{20e3}",
        ),
        ("a\u{fe0f}\u{20e3}", "a\u{20e3}"),
        ("a\u{fe0f}b", "ab"),
        ("\u{e4}\u{fe00}1\u{fe0f}2", "\u{e4}12"),
        ("\u{fe0f}a", "a"),
        ("a\u{34f}b\u{e0101}c", "abc"),
    ] {
        assert_eq!(OutsideText::of_output(text), cleaned, "{text:?}");
    }
}

#[test]
fn output_starts_a_line_where_a_terminal_or_a_viewer_does() {
    for (text, cleaned) in [
        ("10%\r20%\r", "10%\n20%\n"),
        ("a\r\nb\r\r\nc", "a\nb\nc"),
        ("a\u{2028}b\u{2029}c", "a\nb\nc"),
    ] {
        assert_eq!(OutsideText::of_output(text), cleaned, "{text:?}");
    }
}

#[test]
fn outside_text_serializes_as_a_plain_string() {
    let text = plain("pkg\u{7}");

    assert_eq!(serde_json::to_string(&text).unwrap(), r#""pkg""#);
}

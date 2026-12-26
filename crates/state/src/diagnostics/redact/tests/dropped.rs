//! Values beside or around a character that the upload drops. The line is
//! the capture's own. Changed: its address is replaced by the value.

use super::{HOST, JOURNAL, MAC, UUID, ada};
use crate::diagnostics::redact::redact;

/// Every value that is looked for as a word of its own.
const WORDS: [(&str, &str); 6] = [
    ("ada", "<user>"),
    (HOST, "<host>"),
    ("8.8.4.4", "<ip-1>"),
    ("2606:4700:4700::1111", "<ip-1>"),
    (UUID, "<uuid-1>"),
    (MAC, "<mac-1>"),
];

/// The end of a journal line that names `written`, as it is uploaded.
fn uploaded(written: &str) -> String {
    let line = JOURNAL
        .lines()
        .find(|line| line.ends_with("for DNS server 192.168.5.3."))
        .unwrap()
        .replace("192.168.5.3.", written);

    let redacted = redact(&line, &ada());
    let (_, rest) = redacted.text().split_once("for DNS server ").unwrap();

    rest.to_owned()
}

/// Names every wrong case at once, not only the first.
#[track_caller]
fn check(cases: impl IntoIterator<Item = (String, String)>) {
    let wrong: Vec<_> = cases
        .into_iter()
        .map(|(written, wanted)| (uploaded(&written), wanted, written))
        .filter(|(found, wanted, _)| found != wanted)
        .collect();

    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_value_is_found_where_a_line_starts_or_ends_unseen() {
    check(WORDS.into_iter().flat_map(|(value, stand_in)| {
        ["\r", "\u{2028}", "\u{2029}", "\r\n"].map(|line_break| {
            (
                format!("next{line_break}{value}{line_break}next"),
                format!("next\n{stand_in}\nnext"),
            )
        })
    }));
}

/// An escape character stands where the terminal's sequence was cut.
#[test]
fn a_value_is_found_when_a_dropped_character_parts_it_from_a_word() {
    check(WORDS.into_iter().flat_map(|(value, stand_in)| {
        [
            "\u{200b}",
            "\u{200d}",
            "\u{202e}",
            "\u{7}",
            "\u{1b}",
            "\u{fe0f}",
            "\u{34f}",
            "\u{e0101}",
        ]
        .map(|dropped| {
            (
                format!("next{dropped}{value}{dropped}next"),
                format!("next{stand_in}next"),
            )
        })
    }));
}

#[test]
fn a_value_is_found_with_dropped_characters_inside() {
    for (value, stand_in) in WORDS {
        for dropped in [
            "\u{200b}",
            "\u{200d}",
            "\u{200d}\u{200b}",
            "\u{1b}",
            "\u{fe0f}",
            "\u{34f}",
            "\u{e0101}",
        ] {
            check((1..value.len()).map(|at| {
                let (start, end) = value.split_at(at);

                (
                    format!("next {start}{dropped}{end} next"),
                    format!("next {stand_in} next"),
                )
            }));
        }
    }
}

/// The selector and the keycap stay, and part words.
#[test]
fn a_value_is_found_right_behind_an_emoji() {
    check(WORDS.into_iter().flat_map(|(value, stand_in)| {
        ["\u{2764}\u{fe0f}", "1\u{fe0f}\u{20e3}"]
            .map(|emoji| (format!("{emoji}{value}"), format!("{emoji}{stand_in}")))
    }));
}

/// One gap parts it from the word, another stands inside it.
#[test]
fn a_value_is_found_with_a_gap_at_its_edge_and_one_inside() {
    for (value, stand_in) in WORDS {
        for before in ["next\u{200b}", "\u{2764}\u{fe0f}"] {
            check((1..value.len()).map(|at| {
                let (start, end) = value.split_at(at);

                (
                    format!("{before}{start}\u{200b}{end}"),
                    format!("{}{stand_in}", before.trim_end_matches('\u{200b}')),
                )
            }));
        }
    }
}

/// A number before the address would make one that is none.
#[test]
fn an_address_is_found_behind_a_glued_number() {
    assert_eq!(uploaded("99\u{200b}8.8.4.4"), "99<ip-1>");
    assert_eq!(uploaded("add\u{200b}2606:4700:4700::1111"), "add<ip-1>");
}

/// The user's name also stands in the stand-in.
#[test]
fn a_stand_in_is_not_replaced_again() {
    let known = super::lima();

    assert_eq!(redact("by \u{200b}user", &known).text(), "by <user>");
    assert_eq!(redact("by \u{200b}user", &known).total(), 1);
}

#[test]
fn a_split_value_keeps_its_number() {
    assert_eq!(
        uploaded("8.8.4.4 1.1.1.1 8.8.\u{200b}4.4"),
        "<ip-1> <ip-2> <ip-1>"
    );
}

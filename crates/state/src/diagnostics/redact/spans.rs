//! Where values stand in a text whose dropped characters are marked.

use core::cmp::Reverse;
use core::ops::Range;

use regex::Regex;
use toolbox_text::{SEAM, without_seams};

pub(super) type Span = Range<usize>;

/// One value, and what a stand-in says of it.
#[derive(Clone, Debug)]
pub(super) struct Found {
    pub span: Span,
    pub kind: &'static str,
    /// Equal for two ways to write one value. `None` when there is only one
    /// value of the kind.
    pub key: Option<String>,
}

/// A text to look at. A dropped character parts words, so the places where
/// one stood are known.
#[derive(Debug)]
pub(super) struct View<'text> {
    pub text: &'text str,
    pub seams: &'text [usize],
}

impl View<'_> {
    /// The text before and behind `span`, none at a seam.
    pub fn around(&self, span: &Span) -> (&str, &str) {
        let parted = |at: usize| self.seams.binary_search(&at).is_ok();
        let before = self.text.get(..span.start).filter(|_| !parted(span.start));
        let behind = self.text.get(span.end..).filter(|_| !parted(span.end));

        (before.unwrap_or_default(), behind.unwrap_or_default())
    }

    /// Wherever `value` stands, also where two of them overlap.
    pub fn literals(&self, value: &str) -> Vec<Span> {
        if value.is_empty() {
            return Vec::new();
        }

        self.text
            .char_indices()
            .filter(|(at, _)| {
                self.text
                    .get(*at..)
                    .is_some_and(|rest| rest.starts_with(value))
            })
            .map(|(at, _)| at..at + value.len())
            .collect()
    }

    /// Wherever `value` is a word of its own, also with its dashes as
    /// systemd escapes them. An underscore goes on with a word.
    pub fn names(&self, value: &str) -> Vec<Span> {
        let mut spans = self.literals(value);

        if value.contains('-') {
            spans.extend(self.literals(&value.replace('-', r"\x2d")));
        }

        spans.retain(|span| self.is_word(span, |next| next == '_' || next.is_alphanumeric()));
        spans
    }

    /// The group of `pattern`, or all of it without one, wherever it is a
    /// word of its own. Matches can overlap, as the first of two can be no
    /// word.
    pub fn words(&self, pattern: &Regex) -> Vec<Span> {
        let mut spans = Vec::new();
        let mut from = 0;

        while let Some(found) = pattern.captures_at(self.text, from) {
            let (Some(whole), Some(value)) = (found.get(0), found.iter().flatten().last()) else {
                break;
            };

            if self.is_word(&whole.range(), char::is_alphanumeric) {
                spans.push(value.range());
            }

            let first = whole.as_str().chars().next().map_or(1, char::len_utf8);
            from = whole.start() + first;
        }

        spans
    }

    /// `joins` says what goes on with a word.
    fn is_word(&self, span: &Span, joins: fn(char) -> bool) -> bool {
        let (before, behind) = self.around(span);

        (!before.ends_with(joins) || ends_escaped(before)) && !behind.starts_with(joins)
    }
}

/// The values `find` gives, in order and apart. It looks at the text with
/// its seams and without them, as one can stand inside a value.
///
/// Values that overlap go as one, under the name of the longest.
pub(super) fn both_ways(text: &str, find: impl Fn(&View<'_>) -> Vec<Found>) -> Vec<Found> {
    let mut found = find(&View { text, seams: &[] });

    if text.contains(SEAM) {
        found.extend(within_words(text, find));
    }

    found.sort_by_key(|value| (value.span.start, Reverse(value.span.end)));

    let mut apart: Vec<Found> = Vec::new();
    let mut longest = 0;

    for value in found {
        let length = value.span.len();

        match apart.last_mut() {
            Some(last) if value.span.start < last.span.end => {
                let whole = last.span.start..last.span.end.max(value.span.end);

                if length > longest {
                    longest = length;
                    *last = value;
                }

                last.span = whole;
            }
            _ => {
                longest = length;
                apart.push(value);
            }
        }
    }

    apart
}

/// The values of the text without its seams, at their places in `text`.
fn within_words(text: &str, find: impl Fn(&View<'_>) -> Vec<Found>) -> Vec<Found> {
    let width = SEAM.len_utf8();

    // Where each seam stood, counted without the seams before it.
    let seams: Vec<usize> = text
        .match_indices(SEAM)
        .enumerate()
        .map(|(before, (at, _))| at - before * width)
        .collect();

    let mut found = find(&View {
        text: &without_seams(text),
        seams: &seams,
    });

    for value in &mut found {
        let start = seams.partition_point(|seam| *seam <= value.span.start);
        let end = seams.partition_point(|seam| *seam < value.span.end);

        value.span = value.span.start + start * width..value.span.end + end * width;
    }

    found
}

/// systemd escapes a sign of a unit's name as `\x2d`, whose digit is no
/// part of the word behind it.
const fn ends_escaped(before: &str) -> bool {
    matches!(
        before.as_bytes(),
        [.., b'\\', b'x', tens, ones] if tens.is_ascii_hexdigit() && ones.is_ascii_hexdigit()
    )
}

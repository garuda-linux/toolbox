//! The lines of a diff as the review lays them out: what each line is and
//! its number in the file as it is and as edited.

use toolbox_text::OutsideText;

use super::{Change, Diff, NO_LINE_BREAK, counts};

/// The lines of the edited file a run of changes covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Covered {
    pub first: u32,
    pub last: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The start of a run of lines, said as the lines it covers.
    Hunk(Covered),
    Same,
    Added,
    Removed,
    /// diff's own words, such as the missing line break at the end.
    Note,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    /// The number in the file as it is, `None` for an added line.
    pub old: Option<u32>,
    /// The number in the edited file, `None` for a removed line.
    pub new: Option<u32>,
    /// The line as the plain diff has it, its `+` or `-` included, which a
    /// screen reader hears.
    pub line: OutsideText,
}

impl Row {
    /// The line's text without its mark.
    pub fn text(&self) -> &str {
        match self.kind {
            Kind::Same | Kind::Added | Kind::Removed => self.line.get(1..).unwrap_or_default(),
            Kind::Hunk(_) | Kind::Note => self.line.as_str(),
        }
    }

    const fn unnumbered(kind: Kind, line: OutsideText) -> Self {
        Self {
            kind,
            old: None,
            new: None,
            line,
        }
    }
}

impl Diff<'_> {
    /// The lines of [`Diff::plain`], each numbered in both files.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();

        for hunk in self.hunks() {
            let (old_count, new_count) = counts(hunk.lines);
            let header = format!(
                "@@ -{},{old_count} +{},{new_count} @@",
                hunk.old_start, hunk.new_start
            );

            let (mut old, mut new) = (number(hunk.old_start), number(hunk.new_start));

            rows.push(Row::unnumbered(
                Kind::Hunk(covered(number(hunk.new_start), number(new_count))),
                OutsideText::keep_lines(&header),
            ));

            for line in hunk.lines {
                let (kind, mark, numbers) = match line.change {
                    Change::Added => (Kind::Added, '+', (None, Some(next(&mut new)))),
                    Change::Removed => (Kind::Removed, '-', (Some(next(&mut old)), None)),
                    Change::Same => (
                        Kind::Same,
                        ' ',
                        (Some(next(&mut old)), Some(next(&mut new))),
                    ),
                };

                let (content, ended) = line
                    .text
                    .strip_suffix('\n')
                    .map_or((line.text, false), |content| (content, true));

                rows.push(Row {
                    kind,
                    old: numbers.0,
                    new: numbers.1,
                    line: OutsideText::keep_lines(&format!("{mark}{content}")),
                });

                if !ended {
                    rows.push(Row::unnumbered(
                        Kind::Note,
                        OutsideText::keep_lines(NO_LINE_BREAK),
                    ));
                }
            }
        }

        rows
    }
}

/// The first and last line of the new text a hunk covers. A hunk that
/// only removes covers the line before.
pub(super) fn covered(start: u32, count: u32) -> Covered {
    let first = start.max(1);
    let last = start.saturating_add(count.saturating_sub(1));

    Covered {
        first,
        last: last.max(first),
    }
}

fn number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

const fn next(number: &mut u32) -> u32 {
    let this = *number;
    *number = this.saturating_add(1);
    this
}

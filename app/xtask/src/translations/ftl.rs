//! Writes a value as Fluent and puts it into a file, line by line, so
//! every message an import does not change keeps its bytes.

#[cfg(test)]
mod tests;

use fluent_syntax::ast::{
    Entry, Expression, Identifier, InlineExpression, Message, Pattern, PatternElement, Resource,
    Variant, VariantKey,
};
use fluent_syntax::serializer::serialize;

use crate::catalog_ftl::UNTRANSLATED;
use crate::translations::model::{Choice, Part, Plural, Value};

type Element = PatternElement<String>;

#[derive(Debug)]
pub enum Edit {
    /// Puts `lines` in place of the message `id` and of its untranslated
    /// mark.
    Replace { id: String, lines: String },
    /// Adds `lines` after the message `after`, or at the end.
    Insert {
        after: Option<String>,
        lines: String,
    },
}

/// A message's lines in a file: its first line, the one after its last,
/// and the line of its untranslated mark.
struct Span {
    id: String,
    start: usize,
    end: usize,
    mark: Option<usize>,
}

/// Which ends of the pattern a text reaches. Fluent drops the spaces there.
#[derive(Clone, Copy)]
struct Edges {
    starts: bool,
    ends: bool,
}

/// `id` with `value` as fluent-syntax's serializer lays it out, without
/// a final line break.
pub fn render(id: &str, value: &Value) -> String {
    let elements = match value {
        Value::Plain(parts) => pattern(parts),
        Value::Choice(Choice {
            var,
            default,
            variants,
        }) => vec![select(var, variants, |key| key == default)],
    };

    let message = Message {
        id: Identifier {
            name: id.to_owned(),
        },
        value: Some(Pattern { elements }),
        attributes: Vec::new(),
        comment: None,
    };

    let serialized = serialize(&Resource {
        body: vec![Entry::Message(message)],
    });

    // The serializer indents a blank line of a block too.
    serialized
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The message `id` with the plain text `text`.
pub fn plain_message(id: &str, text: &str) -> String {
    render(id, &Value::Plain(vec![Part::Text(text.to_owned())]))
}

fn pattern(parts: &[Part]) -> Vec<Element> {
    let mut elements = Vec::new();

    for (at, part) in parts.iter().enumerate() {
        match part {
            Part::Text(text) => {
                let edges = Edges {
                    starts: at == 0,
                    ends: at + 1 == parts.len(),
                };

                text_elements(text, edges, &mut elements);
            }
            Part::Var(name) => elements.push(placeable(Expression::Inline(variable(name)))),
            Part::Plural(Plural { var, variants }) => {
                elements.push(select(var, variants, |key| key == "other"));
            }
        }
    }

    elements
}

fn select(var: &str, variants: &[(String, Vec<Part>)], default: impl Fn(&str) -> bool) -> Element {
    let variants = variants
        .iter()
        .map(|(key, branch)| Variant {
            key: VariantKey::Identifier { name: key.clone() },
            value: Pattern {
                elements: pattern(branch),
            },
            default: default(key),
        })
        .collect();

    placeable(Expression::Select {
        selector: variable(var),
        variants,
    })
}

const fn placeable(expression: Expression<String>) -> Element {
    PatternElement::Placeable { expression }
}

fn variable(name: &str) -> InlineExpression<String> {
    InlineExpression::VariableReference {
        id: Identifier {
            name: name.to_owned(),
        },
    }
}

/// Text as pattern elements: braces, a line's leading `[`, `*` or `.`,
/// and spaces Fluent would drop become string literals.
fn text_elements(text: &str, edges: Edges, out: &mut Vec<Element>) {
    let lines: Vec<&str> = text.split('\n').collect();
    let count = lines.len();

    for (number, line) in lines.iter().enumerate() {
        let line_edges = Edges {
            starts: number > 0 || edges.starts,
            ends: number + 1 == count && edges.ends,
        };

        escape_line(line, line_edges, out);

        if number + 1 < count {
            push_text(out, "\n");
        }
    }
}

fn escape_line(line: &str, edges: Edges, out: &mut Vec<Element>) {
    let body = line.trim_start_matches(' ');
    let lead = line.strip_suffix(body).unwrap_or_default();
    let core = if edges.ends {
        body.trim_end_matches(' ')
    } else {
        body
    };

    let tail = body.strip_prefix(core).unwrap_or_default();

    if !lead.is_empty() {
        if edges.starts {
            out.push(literal(lead));
        } else {
            push_text(out, lead);
        }
    }

    for (at, character) in core.chars().enumerate() {
        let leading =
            at == 0 && edges.starts && lead.is_empty() && matches!(character, '[' | '*' | '.');

        if leading || matches!(character, '{' | '}') {
            out.push(literal(&character.to_string()));
        } else {
            push_text(out, character.encode_utf8(&mut [0; 4]));
        }
    }

    if !tail.is_empty() {
        out.push(literal(tail));
    }
}

/// Joins `text` to the text before it on its line. The serializer indents
/// only what follows a line break it wrote, so a text element never runs
/// past one.
fn push_text(out: &mut Vec<Element>, text: &str) {
    if let Some(PatternElement::TextElement { value }) = out.last_mut()
        && !value.ends_with('\n')
    {
        value.push_str(text);
    } else {
        out.push(PatternElement::TextElement {
            value: text.to_owned(),
        });
    }
}

fn literal(text: &str) -> Element {
    let value = text.replace('\\', "\\\\").replace('"', "\\\"");
    placeable(Expression::Inline(InlineExpression::StringLiteral {
        value,
    }))
}

fn message_id(line: &str) -> Option<&str> {
    let (head, _) = line.split_once('=')?;
    let id = head.trim_end();
    let valid = id.starts_with(|first: char| first.is_ascii_alphabetic())
        && id
            .chars()
            .all(|part| part.is_ascii_alphanumeric() || part == '-' || part == '_');

    valid.then_some(id)
}

fn spans(lines: &[&str]) -> Vec<Span> {
    let mut found = Vec::new();
    let mut at = 0;

    while let Some(line) = lines.get(at) {
        let Some(id) = message_id(line) else {
            at += 1;
            continue;
        };

        let mut end = at + 1;
        while lines
            .get(end)
            .is_some_and(|next| next.starts_with(' ') || next.starts_with('}'))
        {
            end += 1;
        }

        let mark = at
            .checked_sub(1)
            .filter(|before| lines.get(*before) == Some(&UNTRANSLATED));

        found.push(Span {
            id: id.to_owned(),
            start: at,
            end,
            mark,
        });
        at = end;
    }

    found
}

pub fn marked(file: &str) -> Vec<String> {
    let lines: Vec<&str> = file.lines().collect();

    spans(&lines)
        .into_iter()
        .filter(|span| span.mark.is_some())
        .map(|span| span.id)
        .collect()
}

/// The lines of the message `id` as they stand in `file`, without its mark
/// and final line break.
pub fn message_lines(file: &str, id: &str) -> Option<String> {
    let lines: Vec<&str> = file.lines().collect();
    let span = spans(&lines).into_iter().find(|span| span.id == id)?;

    Some(lines.get(span.start..span.end)?.join("\n"))
}

/// The messages not marked untranslated, each with its value as it
/// stands in the file.
pub fn unmarked_values(file: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = file.lines().collect();

    spans(&lines)
        .into_iter()
        .filter(|span| span.mark.is_none())
        .filter_map(|span| {
            let (_, first) = lines.get(span.start)?.split_once('=')?;
            let rest = lines.get(span.start + 1..span.end)?;
            let value = core::iter::once(first.strip_prefix(' ').unwrap_or(first))
                .chain(rest.iter().copied())
                .collect::<Vec<_>>()
                .join("\n");

            Some((span.id, value))
        })
        .collect()
}

/// `file` with `edits` applied. A message not in the file is skipped.
pub fn apply(file: &str, edits: &[Edit]) -> String {
    let lines: Vec<&str> = file.lines().collect();
    let found = spans(&lines);
    let mut replaced: Vec<(usize, usize, &str)> = Vec::new();
    let mut inserted: Vec<(usize, &str)> = Vec::new();

    for edit in edits {
        match edit {
            Edit::Replace { id, lines: new } => {
                if let Some(span) = found.iter().find(|span| span.id == *id) {
                    replaced.push((span.mark.unwrap_or(span.start), span.end, new));
                }
            }
            Edit::Insert { after, lines: new } => {
                let place = after
                    .as_ref()
                    .and_then(|id| found.iter().find(|span| span.id == *id))
                    .map_or(lines.len(), |span| span.end);

                inserted.push((place, new));
            }
        }
    }

    let mut out = String::new();
    let mut at = 0;

    loop {
        for (_, new) in inserted.iter().filter(|(place, _)| *place == at) {
            out.push_str(new);
            out.push('\n');
        }

        let Some(line) = lines.get(at) else {
            break;
        };

        if let Some((_, end, new)) = replaced.iter().find(|(start, _, _)| *start == at) {
            out.push_str(new);
            out.push('\n');
            at = *end;
            continue;
        }

        out.push_str(line);
        out.push('\n');
        at += 1;
    }

    out
}

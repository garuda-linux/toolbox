//! `separate-statements`: a multiline `let` or a closing block needs a blank
//! line before the next statement. Cramped steps blur together and read like
//! generated text. A block of up to three statements is one step, and guards
//! in a row are one list of conditions, so both may stay packed. A guard is
//! an `if` without `else` or a `let ... else` whose block ends by leaving. A
//! call that never returns, such as `process::exit`, is not recognised.

use tree_sitter::Node;

use crate::finding::Finding;
use crate::source::{Source, last_segment};

pub(super) const RULE: &str = "separate-statements";

/// The tail expression counts, comments and attributes do not.
const MOST_PACKED: usize = 3;

const LEAVING_MACROS: [&str; 5] = ["bail", "panic", "todo", "unimplemented", "unreachable"];

pub fn check(source: &Source<'_>, findings: &mut Vec<Finding>) {
    for block in source.nodes_of_kind("block") {
        let mut cursor = block.walk();
        let children: Vec<_> = block.named_children(&mut cursor).collect();
        let statements = children.iter().filter(|node| !is_ignorable(node.kind()));

        if statements.count() <= MOST_PACKED {
            continue;
        }

        for (prev, next) in children.iter().zip(children.iter().skip(1)) {
            if is_ignorable(prev.kind()) || is_ignorable(next.kind()) {
                continue;
            }

            if !needs_space(source, *prev) || (is_guard(source, *prev) && is_guard(source, *next)) {
                continue;
            }

            if next.start_position().row == prev.end_position().row + 1 {
                findings.push(
                    Finding::new(
                        next.start_position(),
                        RULE,
                        format!(
                            "Multiline {} touches the next statement.",
                            describe(prev.kind())
                        ),
                        "Cramped steps blur together and hide where one step ends.",
                    )
                    .fix("Add a blank line between them.")
                    .fixed_by_blank_above(),
                );
            }
        }
    }
}

/// A multiline `let` always, or a statement closing with a block (`if`, `for`,
/// `match` and the like). Builder chains and calls ending with a semicolon
/// stay grouped.
fn needs_space(source: &Source<'_>, prev: Node<'_>) -> bool {
    if prev.start_position().row == prev.end_position().row {
        return false;
    }

    if prev.kind() == "let_declaration" {
        return true;
    }

    source.node_text(prev).trim_end().ends_with('}')
}

fn is_guard(source: &Source<'_>, statement: Node<'_>) -> bool {
    let node = expression(statement);
    let block = match node.kind() {
        "if_expression" if node.child_by_field_name("alternative").is_none() => {
            node.child_by_field_name("consequence")
        }
        "let_declaration" => node.child_by_field_name("alternative"),
        _ => None,
    };

    block.is_some_and(|block| ends_by_leaving(source, block))
}

fn ends_by_leaving(source: &Source<'_>, block: Node<'_>) -> bool {
    let mut cursor = block.walk();
    let last = block
        .named_children(&mut cursor)
        .filter(|node| !is_ignorable(node.kind()))
        .last()
        .map(expression);

    last.is_some_and(|last| match last.kind() {
        "return_expression" | "break_expression" | "continue_expression" => true,
        "macro_invocation" => last
            .child_by_field_name("macro")
            .is_some_and(|name| LEAVING_MACROS.contains(&last_segment(source.node_text(name)))),
        _ => false,
    })
}

fn expression(statement: Node<'_>) -> Node<'_> {
    if statement.kind() == "expression_statement" {
        statement.named_child(0).unwrap_or(statement)
    } else {
        statement
    }
}

/// Comments already separate the steps around them, attributes belong to the
/// statement below them and a label to its block, so neither side of those
/// pairs is reported.
fn is_ignorable(kind: &str) -> bool {
    matches!(
        kind,
        "line_comment" | "block_comment" | "attribute_item" | "inner_attribute_item" | "label"
    )
}

fn describe(kind: &str) -> &'static str {
    if kind == "let_declaration" {
        "`let`"
    } else {
        "block"
    }
}

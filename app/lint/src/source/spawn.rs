//! String literals, and the programs `Command::new` calls name with one. A
//! program in a variable, a `const` of another file or a `Program` is out of
//! reach of a syntax rule.

use tree_sitter::{Node, Point};

use super::Source;

const LITERALS: [&str; 2] = ["string_literal", "raw_string_literal"];

/// `std::process::Command`, tokio's and `PtyCommand` all end in this.
const SPAWN: &str = "Command::new";

const PATH: &str = "Path::new";

pub struct Literal<'t> {
    pub at: Point,
    pub value: &'t str,
}

/// Every string literal of the file, in source order.
pub fn string_literals<'t>(source: &Source<'t>) -> Vec<Literal<'t>> {
    let mut found: Vec<Literal<'t>> = LITERALS
        .iter()
        .flat_map(|kind| source.nodes_of_kind(kind))
        .map(|node| literal(source, node))
        .collect();

    found.sort_by_key(|literal| (literal.at.row, literal.at.column));
    found
}

/// The first argument of every `Command::new` call that is a string literal,
/// a `const` of this file that holds one, or either inside `Path::new`. The
/// literal's place is the argument's.
pub fn spawned_literals<'t>(source: &Source<'t>) -> Vec<Literal<'t>> {
    source
        .nodes_of_kind("call_expression")
        .into_iter()
        .filter_map(|call| {
            let first = first_argument(source, call, SPAWN)?;
            let value = program(source, first)?;

            Some(Literal {
                at: first.start_position(),
                value: literal(source, value).value,
            })
        })
        .collect()
}

/// The first argument of `node` when it calls a function whose path ends in `function`.
fn first_argument<'t>(source: &Source<'t>, node: Node<'t>, function: &str) -> Option<Node<'t>> {
    let called = node.child_by_field_name("function")?;
    if node.kind() != "call_expression" || !source.node_text(called).ends_with(function) {
        return None;
    }

    node.child_by_field_name("arguments")?.named_child(0)
}

fn program<'t>(source: &Source<'t>, argument: Node<'t>) -> Option<Node<'t>> {
    let argument = first_argument(source, argument, PATH).unwrap_or(argument);
    if LITERALS.contains(&argument.kind()) {
        return Some(argument);
    }

    if argument.kind() != "identifier" {
        return None;
    }

    let name = source.node_text(argument);
    source
        .nodes_of_kind("const_item")
        .into_iter()
        .filter(|item| {
            item.child_by_field_name("name")
                .is_some_and(|ident| source.node_text(ident) == name)
        })
        .find_map(|item| item.child_by_field_name("value"))
        .filter(|value| LITERALS.contains(&value.kind()))
}

/// The text between the quotes, past an `r` and its hashes.
fn literal<'t>(source: &Source<'t>, node: Node<'_>) -> Literal<'t> {
    let value = source
        .node_text(node)
        .trim_start_matches('r')
        .trim_matches('#')
        .trim_matches('"');

    Literal {
        at: node.start_position(),
        value,
    }
}

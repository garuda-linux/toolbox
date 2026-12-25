//! A `map_err` whose whole result is text, so the type of the error and its
//! causes are gone. Text as a field of a typed error is none of its business.
//!
//! Out of reach are a function of this repository that returns text, and an
//! `if` or `match` in the closure whose arms are text.

use tree_sitter::Node;

use crate::source::{Place, Source};

pub(super) fn texts<'t>(source: &Source<'t>, place: &Place<'_>) -> Vec<Node<'t>> {
    source
        .method_calls(place, "map_err")
        .into_iter()
        .filter_map(|(call, _)| {
            let mapped = call.child_by_field_name("arguments")?.named_child(0)?;
            is_text(source, mapped.child_by_field_name("body").unwrap_or(mapped)).then_some(call)
        })
        .collect()
}

/// Whether `node` is text, or a function that makes it.
fn is_text<'t>(source: &Source<'t>, node: Node<'t>) -> bool {
    let text = source.node_text(node);
    match node.kind() {
        "block" => {
            let mut cursor = node.walk();
            node.named_children(&mut cursor)
                .last()
                .is_some_and(|last| is_text(source, last))
        }
        "macro_invocation" => text.starts_with("format!"),
        "call_expression" => {
            text.starts_with("String::from(")
                || source
                    .method_call(node)
                    .is_some_and(|(method, _)| method == "to_string")
        }
        _ => text.ends_with("ToString::to_string"),
    }
}

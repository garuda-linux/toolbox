//! `string-error`: a `Result<_, String>` type. It cannot see an alias of
//! `Result` or `String`, a `type Error = String` or a type inside a macro.

use tree_sitter::Node;

use super::excerpt;
use crate::finding::Finding;
use crate::source::{Place, Source, is_comment, last_segment};

pub(super) const RULE: &str = "string-error";

const STRINGS: [&str; 3] = ["String", "std::string::String", "alloc::string::String"];

pub fn check(source: &Source<'_>, place: &Place<'_>, findings: &mut Vec<Finding>) {
    for node in source.shipped_nodes(place, "generic_type") {
        if !is_string_result(source, node) {
            continue;
        }

        findings.push(
            Finding::new(
                node.start_position(),
                RULE,
                format!(
                    "`{}` has text for an error.",
                    excerpt(source.node_text(node))
                ),
                "A caller cannot match on text or reach the error that caused it.",
            )
            .fix("Return a `thiserror` enum, or `anyhow::Result` in a binary."),
        );
    }
}

fn is_string_result(source: &Source<'_>, node: Node<'_>) -> bool {
    let named_result = node
        .child_by_field_name("type")
        .is_some_and(|name| last_segment(source.node_text(name)) == "Result");

    let Some(arguments) = node.child_by_field_name("type_arguments") else {
        return false;
    };

    let mut cursor = arguments.walk();
    let error = arguments
        .named_children(&mut cursor)
        .filter(|argument| !is_comment(argument.kind()))
        .nth(1);

    named_result && error.is_some_and(|error| STRINGS.contains(&source.node_text(error)))
}

//! A queue guard that answers `None` because a part is missing. `None` holds
//! Apply until the guard is asked again, for ever when the part never comes.
//!
//! `Guard::recheck` returns the guards as one function pointer type, so their
//! return type `Option<Vec<Rejected>>` tells them. Helpers that hand such an
//! answer on have it too.
//!
//! Out of reach is a `None` from another function that asks for the part,
//! from `Domain::state`, or out of a `match` or `if let`.

use std::sync::LazyLock;

use regex::Regex;
use tree_sitter::Node;

use crate::pattern::re;
use crate::source::{Place, Source, ancestors};

static ANSWER: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(\w+::)*Option<(\w+::)*Vec<(\w+::)*Rejected>>$"));

/// The methods of `Option` that answer `None` for `None`.
const KEEP_NONE: [&str; 8] = [
    "and", "and_then", "as_ref", "cloned", "copied", "filter", "map", "zip",
];

/// Every `?` and every `else` with a `return None` on a part in a guard.
pub(super) fn silent_waits<'t>(source: &Source<'t>, place: &Place<'_>) -> Vec<Node<'t>> {
    let mut leaves = source.shipped_nodes(place, "let_declaration");
    leaves.retain(|binding| {
        binding
            .child_by_field_name("alternative")
            .is_some_and(|block| without_blanks(source, block).contains("returnNone"))
    });

    leaves.extend(source.shipped_nodes(place, "try_expression"));
    leaves.retain(|leave| {
        in_guard(source, *leave)
            && leave
                .child_by_field_name("value")
                .or_else(|| leave.named_child(0))
                .is_some_and(|value| is_part(source, value))
    });

    leaves
}

/// Whether `node` leaves a guard and not a closure in it.
fn in_guard(source: &Source<'_>, node: Node<'_>) -> bool {
    ancestors(node)
        .find(|around| matches!(around.kind(), "closure_expression" | "function_item"))
        .and_then(|around| around.child_by_field_name("return_type"))
        .is_some_and(|answer| ANSWER.is_match(&without_blanks(source, answer)))
}

/// Whether `node` is `None` where a part is missing.
fn is_part<'t>(source: &Source<'t>, node: Node<'t>) -> bool {
    if node.kind() == "identifier" {
        return source
            .bound_value(node)
            .is_some_and(|value| is_part(source, value));
    }

    source.method_call(node).is_some_and(|(method, receiver)| {
        method == "part" || (KEEP_NONE.contains(&method) && is_part(source, receiver))
    })
}

fn without_blanks(source: &Source<'_>, node: Node<'_>) -> String {
    source.node_text(node).split_whitespace().collect()
}

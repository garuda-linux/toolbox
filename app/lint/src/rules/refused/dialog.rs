//! A kit `Modal`, also through a local, whose `.show(..)` draws the answer
//! buttons of the kit without `above_answers`. A tall body then pushes them
//! out of a small window.
//!
//! Out of reach are buttons drawn by a function the closure calls, buttons
//! of another kind and a closure that stands in a local.

use std::sync::LazyLock;

use regex::Regex;
use tree_sitter::Node;

use crate::pattern::re;
use crate::source::{Place, Source};

static ANSWERS: LazyLock<Regex> = LazyLock::new(|| re(r"\b(confirm_buttons\w*|run_now_buttons)\("));

pub(super) fn shared_room<'t>(source: &Source<'t>, place: &Place<'_>) -> Vec<Node<'t>> {
    source
        .method_calls(place, "show")
        .into_iter()
        .filter(|(_, dialog)| is_modal(source, *dialog))
        .filter_map(|(call, _)| {
            let drawn = source.node_text(call.child_by_field_name("arguments")?);
            (ANSWERS.is_match(drawn) && !drawn.contains("above_answers(")).then_some(call)
        })
        .collect()
}

fn is_modal<'t>(source: &Source<'t>, node: Node<'t>) -> bool {
    if let Some((_, receiver)) = source.method_call(node) {
        return is_modal(source, receiver);
    }

    if let Some(value) = source.bound_value(node) {
        return is_modal(source, value);
    }

    node.child_by_field_name("function")
        .is_some_and(|function| source.node_text(function).ends_with("Modal::new"))
}

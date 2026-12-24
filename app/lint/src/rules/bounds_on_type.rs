//! `bounds-on-type`: a `struct` or `enum` that asks its type parameter for a
//! trait such as `Clone`. It cannot see a trait of this repository that has
//! one of them as a supertrait.

use tree_sitter::Node;

use crate::finding::Finding;
use crate::source::{Place, Source, last_segment};

pub(super) const RULE: &str = "bounds-on-type";

const TRAITS: [&str; 9] = [
    "Clone",
    "Debug",
    "PartialEq",
    "PartialOrd",
    "Display",
    "Default",
    "Error",
    "Serialize",
    "Deserialize",
];

pub fn check(source: &Source<'_>, place: &Place<'_>, findings: &mut Vec<Finding>) {
    for bounds in source.shipped_nodes(place, "trait_bounds") {
        if !on_type_definition(bounds) {
            continue;
        }

        let mut cursor = bounds.walk();
        for bound in bounds.named_children(&mut cursor) {
            let name = last_segment(source.node_text(trait_name(bound)));
            if !TRAITS.contains(&name) {
                continue;
            }

            findings.push(
                Finding::new(
                    bound.start_position(),
                    RULE,
                    format!("The type definition asks for `{name}`."),
                    "Every impl and every type that holds this one has to repeat the bound.",
                )
                .fix("Move the bound to the `impl` or the function that needs it."),
            );
        }
    }
}

/// Bounds stand in a parameter or a `where` predicate, and that in the list
/// or clause of its item.
fn on_type_definition(bounds: Node<'_>) -> bool {
    bounds
        .parent()
        .and_then(|bounded| bounded.parent())
        .and_then(|list| list.parent())
        .is_some_and(|item| matches!(item.kind(), "struct_item" | "enum_item"))
}

/// The trait without `for<'a>` and type arguments.
fn trait_name(bound: Node<'_>) -> Node<'_> {
    core::iter::successors(Some(bound), |node| node.child_by_field_name("type"))
        .last()
        .unwrap_or(bound)
}

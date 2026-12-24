//! The nodes of a file that end up in the shipped program: none of a test
//! file, and none below an item that only a test build compiles.

use std::sync::LazyLock;

use regex::Regex;
use tree_sitter::Node;

use super::{Imports, Place, Source, is_comment};
use crate::pattern::re;

/// A `cfg` that names test builds alone. One with `not` or another
/// condition may hold in the shipped program.
static TEST_CFG: LazyLock<Regex> = LazyLock::new(|| {
    let test = r#"(test|feature\s*=\s*"(testing|selftest)")"#;
    re(&format!(
        r"^#\[cfg\(({test}|any\({test}(,\s*{test})*\))\)\]$"
    ))
});

impl<'t> Source<'t> {
    /// Every node of `kind` in shipped code, in source order.
    pub fn shipped_nodes(&self, place: &Place<'_>, kind: &str) -> Vec<Node<'t>> {
        if place.is_test() || place.is_test_support() {
            return Vec::new();
        }

        let test_only = self.test_only_items();
        let mut nodes = self.nodes_of_kind(kind);
        nodes.retain(|node| {
            !test_only
                .iter()
                .any(|item| item.byte_range().contains(&node.start_byte()))
        });

        nodes
    }

    /// The shipped calls of a function whose full path is one of `paths`.
    pub fn shipped_calls(&self, place: &Place<'_>, paths: &[&str]) -> Vec<Node<'t>> {
        let imports = Imports::new(self);
        let mut calls = self.shipped_nodes(place, "call_expression");
        calls.retain(|call| {
            imports
                .called_path(self, *call)
                .is_some_and(|path| paths.contains(&path.as_str()))
        });

        calls
    }

    /// The attributes above `item`, past the comments between them.
    pub fn attributes(&self, item: Node<'t>) -> impl Iterator<Item = &'t str> {
        core::iter::successors(item.prev_named_sibling(), Node::prev_named_sibling)
            .take_while(|node| node.kind() == "attribute_item" || is_comment(node.kind()))
            .filter(|node| node.kind() == "attribute_item")
            .map(|node| self.node_text(node))
    }

    /// The items under a [`TEST_CFG`], past what else stands above them.
    fn test_only_items(&self) -> Vec<Node<'t>> {
        self.nodes_of_kind("attribute_item")
            .into_iter()
            .filter(|attribute| TEST_CFG.is_match(self.node_text(*attribute)))
            .filter_map(|attribute| {
                core::iter::successors(attribute.next_named_sibling(), Node::next_named_sibling)
                    .find(|node| node.kind() != "attribute_item" && !is_comment(node.kind()))
            })
            .collect()
    }
}

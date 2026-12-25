//! A parsed file: its comments without markers, where they stand, and the
//! code next to them.

mod code;
mod comment;
mod imports;
mod place;
mod shipped;
mod spawn;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;

pub use code::looks_like_code;
pub use comment::{Comment, Kind, Unit};
pub use imports::{Imports, imported, last_segment};
pub use place::Place;
pub use spawn::{spawned_literals, string_literals};
use tree_sitter::{Language, Node, Parser, Point, Tree};

/// A token of code: what the restating rules compare comment words with.
#[derive(Clone, Copy, Debug)]
pub struct Leaf<'t> {
    pub at: Point,
    pub text: &'t str,
    pub kind: &'t str,
    pub named: bool,
}

pub struct Source<'t> {
    pub text: &'t str,
    pub comments: Vec<Comment<'t>>,
    pub leaves: Vec<Leaf<'t>>,
    pub root: Node<'t>,
    pub lines: Vec<&'t str>,
    /// The named nodes by kind, collected once since most rules ask for some.
    pub nodes: BTreeMap<&'t str, Vec<Node<'t>>>,
}

impl<'t> Source<'t> {
    pub fn new(text: &'t str, tree: &'t Tree) -> Self {
        let mut source = Self {
            text,
            comments: Vec::new(),
            leaves: Vec::new(),
            root: tree.root_node(),
            lines: text.split('\n').collect(),
            nodes: BTreeMap::new(),
        };

        source.collect(tree.root_node());
        source
    }

    pub fn node_text(&self, node: Node<'_>) -> &'t str {
        node.utf8_text(self.text.as_bytes()).unwrap_or_default()
    }

    /// One logical comment each: runs of `//` lines and every other comment.
    pub fn units(&self) -> Vec<Unit<'_, 't>> {
        let mut units: Vec<Unit<'_, 't>> = Vec::new();

        for comment in self.comments.iter().filter(|comment| !comment.directive) {
            match units.last_mut() {
                Some(unit) if unit.last().continues_with(comment) => unit.rest.push(comment),
                _ => units.push(Unit {
                    first: comment,
                    rest: Vec::new(),
                }),
            }
        }

        units
    }

    /// The tokens of the line a comment describes: the next line of code for a
    /// comment on its own lines, the same line for a trailing one.
    pub fn adjacent_code(&self, unit: &Unit<'_, 't>) -> Vec<Leaf<'t>> {
        let last = unit.last();

        if last.alone {
            let next_row = self
                .leaves
                .iter()
                .find(|leaf| leaf.at.row > last.end.row)
                .map(|leaf| leaf.at.row);

            return next_row.map_or_else(Vec::new, |row| self.leaves_on_row(row, usize::MAX));
        }

        let start = last.node.start_position();
        if unit.rest.is_empty() && start.row == last.end.row {
            return self.leaves_on_row(start.row, start.column);
        }

        Vec::new()
    }

    /// Inside a braced block, such as a function, closure, `if` or loop body,
    /// where the code should speak for itself.
    pub fn in_block(node: Node<'_>) -> bool {
        ancestors(node).any(|ancestor| ancestor.kind() == "block")
    }

    /// The item a doc comment documents, past attributes and other comments.
    pub fn documented_item(unit: &Unit<'_, 't>) -> Option<Node<'t>> {
        let mut next = unit.last().node.next_named_sibling();

        while let Some(node) = next {
            if !is_comment(node.kind()) && node.kind() != "attribute_item" {
                return Some(node);
            }

            next = node.next_named_sibling();
        }

        None
    }

    /// Every named node of `kind` outside comments, in source order.
    pub fn nodes_of_kind(&self, kind: &str) -> Vec<Node<'t>> {
        self.nodes.get(kind).cloned().unwrap_or_default()
    }

    /// The value of the last `let` that binds the local `name` where it is
    /// used.
    pub fn bound_value(&self, name: Node<'_>) -> Option<Node<'t>> {
        let local = self.node_text(name);

        self.nodes
            .get("let_declaration")?
            .iter()
            .rfind(|binding| {
                let in_scope = binding.end_byte() <= name.start_byte()
                    && binding
                        .parent()
                        .is_some_and(|block| block.byte_range().contains(&name.start_byte()));

                let named = binding
                    .child_by_field_name("pattern")
                    .is_some_and(|pattern| self.node_text(pattern) == local);

                in_scope && named
            })?
            .child_by_field_name("value")
    }

    /// The method and the receiver of a method call.
    pub fn method_call(&self, node: Node<'t>) -> Option<(&'t str, Node<'t>)> {
        let mut function = node.child_by_field_name("function")?;
        if function.kind() == "generic_function" {
            function = function.child_by_field_name("function")?;
        }

        let method = function.child_by_field_name("field")?;
        Some((
            self.node_text(method),
            function.child_by_field_name("value")?,
        ))
    }

    fn leaves_on_row(&self, row: usize, before_column: usize) -> Vec<Leaf<'t>> {
        self.leaves
            .iter()
            .filter(|leaf| leaf.at.row == row && leaf.at.column < before_column)
            .copied()
            .collect()
    }

    fn line(&self, row: usize) -> &'t str {
        self.lines.get(row).copied().unwrap_or_default()
    }

    fn collect(&mut self, root: Node<'t>) {
        let mut stack = vec![root];

        while let Some(node) = stack.pop() {
            if node.is_named() {
                self.nodes.entry(node.kind()).or_default().push(node);
            }

            if is_comment(node.kind()) {
                let comment = Comment::new(self, node);
                self.comments.push(comment);
            } else if node.child_count() == 0 {
                self.leaves.push(Leaf {
                    at: node.start_position(),
                    text: self.node_text(node),
                    kind: node.kind(),
                    named: node.is_named(),
                });
            } else {
                let mut cursor = node.walk();
                stack.extend(node.children(&mut cursor));
            }
        }

        for nodes in self.nodes.values_mut() {
            nodes.sort_by_key(Node::start_byte);
        }

        self.comments
            .sort_by_key(|comment| comment.node.start_byte());
        self.leaves
            .sort_by_key(|leaf| (leaf.at.row, leaf.at.column));
    }
}

/// The linter reads Rust only.
pub fn is_linted(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "rs")
}

pub fn is_comment(kind: &str) -> bool {
    kind == "line_comment" || kind == "block_comment"
}

pub fn parse(text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&Language::new(tree_sitter_rust::LANGUAGE))
        .ok()?;
    parser.parse(text, None)
}

pub fn ancestors(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    core::iter::successors(node.parent(), Node::parent)
}

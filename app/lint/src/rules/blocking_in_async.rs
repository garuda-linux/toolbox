//! `blocking-in-async`: a call of the standard library that blocks, inside
//! an `async fn` or `async` block.
//!
//! The syntax tree has no types, so a call counts only when its path or the
//! file's `use` items lead to `std`. Out of reach are:
//!
//! - functions of this repository that block inside
//! - `Path::exists`, reads and writes on an open `File`, `Mutex::lock`
//! - a `Command` or `Child` that comes from a parameter or a field
//! - code inside a macro such as `tokio::select!`
//! - closures, since the call that takes one may run it on a thread for
//!   blocking work, as `spawn_blocking` does

use tree_sitter::Node;

use crate::finding::Finding;
use crate::source::{Imports, Place, Source, ancestors};

pub(super) const RULE: &str = "blocking-in-async";

const FILE_CALLS: [&str; 3] = ["open", "create", "create_new"];

/// The methods that block on what a constructor made.
const BLOCKING_METHODS: [(&str, &[&str]); 3] = [
    (
        "std::process::Command::new",
        &["output", "status", "wait", "wait_with_output"],
    ),
    ("std::fs::OpenOptions::new", &["open"]),
    ("std::fs::File::options", &["open"]),
];

/// What names mean in the file: its imports and its locals.
struct Names<'a, 't> {
    source: &'a Source<'t>,
    imports: Imports,
    bindings: Vec<Node<'t>>,
}

impl<'t> Names<'_, 't> {
    fn blocking(&self, call: Node<'t>) -> Option<String> {
        self.imports
            .called_path(self.source, call)
            .filter(|path| is_blocking(path))
            .or_else(|| self.blocking_method(call))
    }

    /// `std::process::Command::new(..).output` for a call of `output` at the
    /// end of such a chain. What is awaited does not block.
    fn blocking_method(&self, call: Node<'t>) -> Option<String> {
        let function = call.child_by_field_name("function")?;
        let awaited = call
            .parent()
            .is_some_and(|parent| parent.kind() == "await_expression");

        if awaited || function.kind() != "field_expression" {
            return None;
        }

        let method = self
            .source
            .node_text(function.child_by_field_name("field")?);

        let made_by = self.origin(function.child_by_field_name("value")?)?;
        BLOCKING_METHODS
            .iter()
            .any(|(constructor, methods)| *constructor == made_by && methods.contains(&method))
            .then(|| format!("{made_by}(..).{method}"))
    }

    /// The function that starts the chain `node` ends, through the locals
    /// that hold a part of it.
    fn origin(&self, mut node: Node<'t>) -> Option<String> {
        loop {
            node = match node.kind() {
                "call_expression" => {
                    let function = node.child_by_field_name("function")?;
                    if function.kind() != "field_expression" {
                        return self.imports.called_path(self.source, node);
                    }

                    function.child_by_field_name("value")?
                }
                "try_expression" | "parenthesized_expression" => node.named_child(0)?,
                "identifier" => self.bound_value(node)?,
                _ => return None,
            };
        }
    }

    /// The value of the last `let` that binds the local `name` where it is
    /// used.
    fn bound_value(&self, name: Node<'t>) -> Option<Node<'t>> {
        let local = self.source.node_text(name);
        self.bindings
            .iter()
            .rfind(|binding| {
                let in_scope = binding.end_byte() <= name.start_byte()
                    && binding
                        .parent()
                        .is_some_and(|block| block.byte_range().contains(&name.start_byte()));

                let named = binding
                    .child_by_field_name("pattern")
                    .is_some_and(|pattern| self.source.node_text(pattern) == local);

                in_scope && named
            })?
            .child_by_field_name("value")
    }
}

pub fn check(source: &Source<'_>, place: &Place<'_>, findings: &mut Vec<Finding>) {
    let names = Names {
        source,
        imports: Imports::new(source),
        bindings: source.nodes_of_kind("let_declaration"),
    };

    for call in source.shipped_nodes(place, "call_expression") {
        if !in_async(call) {
            continue;
        }

        let Some(blocking) = names.blocking(call) else {
            continue;
        };

        findings.push(
            Finding::new(
                call.start_position(),
                RULE,
                format!("`{blocking}` blocks inside async code."),
                "It holds up every other task of the thread until it returns.",
            )
            .fix("Move it into `tokio::task::spawn_blocking`, or use tokio's own version."),
        );
    }
}

/// The innermost function, closure or `async` block around `node` decides.
fn in_async(node: Node<'_>) -> bool {
    ancestors(node)
        .find(|around| {
            matches!(
                around.kind(),
                "async_block" | "closure_expression" | "function_item"
            )
        })
        .is_some_and(|around| {
            let mut cursor = around.walk();
            around
                .children(&mut cursor)
                .any(|child| child.kind() == "async" || is_async_modifier(child))
        })
}

fn is_async_modifier(node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    node.kind() == "function_modifiers"
        && node
            .children(&mut cursor)
            .any(|child| child.kind() == "async")
}

/// Every free function of `std::fs` reads or changes the disk. Its types also
/// have calls that do not, such as `File::from`.
fn is_blocking(path: &str) -> bool {
    path == "std::thread::sleep"
        || path.strip_prefix("std::fs::").is_some_and(|rest| {
            rest.split_once("::")
                .is_none_or(|(kind, call)| kind == "File" && FILE_CALLS.contains(&call))
        })
}

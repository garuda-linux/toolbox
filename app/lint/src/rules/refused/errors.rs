//! Failures that reach neither the caller nor the log.
//!
//! A read is a call of `std::fs`, `rustix::fs`, `toolbox_fs`, `secure::` or
//! `files::`, or one of [`READS`] as a method, also through a local that
//! holds the result. It is lost in `.ok()`, `.unwrap_or_default()`,
//! `let Ok(..) = .. else`, `if let Ok(..)` without `else` and an `Err(_)` or
//! `Err(..)` arm. An error that is built, a log line or a Console message in
//! the branch counts as told.
//!
//! Out of reach are a read inside another function, `is_ok_and`,
//! `unwrap_or(..)`, `flatten()` and a closure that drops the error.
//!
//! A discarded result is only a statement that ends in `.ok()`, not
//! `drop(..)` or `.unwrap_or_default()`. It leaves out `write!` into
//! anything, as a `String` never fails, a sink called `out` or `tty`, and
//! `send`, `recv` and `set` on any value.

use core::iter::successors;
use std::sync::LazyLock;

use regex::Regex;
use tree_sitter::Node;

use crate::pattern::re;
use crate::source::{Imports, Place, Source};

const READS: [&str; 10] = [
    "canonicalize",
    "file_type",
    "metadata",
    "read_dir",
    "read_exact",
    "read_link",
    "read_to_end",
    "read_to_string",
    "symlink_metadata",
    "try_exists",
];

static READ_PATH: LazyLock<Regex> =
    LazyLock::new(|| re(r"^((std|rustix)::fs|toolbox_fs|(\w+::)*(files|secure))::\w"));

/// The `present` of `crates/system` and of `crates/cache` log the failure.
const LOGGED: &str = "files::present";

static IGNORED: LazyLock<Regex> = LazyLock::new(|| re(r"^Err\((_\w*|\.\.)\)$"));

static TOLD: LazyLock<Regex> = LazyLock::new(|| re(r"\b(tracing::|log::|(note|failure)\(|Err\()"));

/// The other end of a channel or the terminal may be gone, and a `OnceLock`
/// keeps its first value.
static MAY_BE_GONE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^writeln!|^write!|\.(try_send|send|recv|recv_timeout|set)\(|\bstd(out|err)\(\)|^(out|tty)\.(write_all|flush)\(",
    )
});

pub(super) fn lost_reads<'t>(source: &Source<'t>, place: &Place<'_>) -> Vec<Node<'t>> {
    let imports = Imports::new(source);
    let is_read = |value: Option<Node<'t>>| {
        value.is_some_and(|value| fails_in_a_read(source, &imports, value))
    };

    let untold = |branch: Option<Node<'t>>| {
        branch.is_none_or(|branch| !TOLD.is_match(source.node_text(branch)))
    };

    let mut lost: Vec<Node<'t>> = ["ok", "unwrap_or_default"]
        .into_iter()
        .flat_map(|method| source.method_calls(place, method))
        .filter(|(call, receiver)| !is_statement(*call) && is_read(Some(*receiver)))
        .map(|(call, _)| call)
        .collect();

    let binds_ok = |node: &Node<'t>| {
        node.child_by_field_name("pattern")
            .is_some_and(|pattern| source.node_text(pattern).starts_with("Ok("))
            && is_read(node.child_by_field_name("value"))
    };

    lost.extend(
        source
            .shipped_nodes(place, "let_declaration")
            .into_iter()
            .filter(binds_ok)
            .filter(|binding| {
                let other = binding.child_by_field_name("alternative");
                other.is_some() && untold(other)
            }),
    );

    lost.extend(
        source
            .shipped_nodes(place, "let_condition")
            .into_iter()
            .filter(binds_ok)
            .filter(|condition| {
                successors(condition.parent(), Node::parent)
                    .find(|around| around.kind() != "let_chain")
                    .is_some_and(|around| {
                        around.kind() == "if_expression"
                            && around.child_by_field_name("alternative").is_none()
                    })
            }),
    );

    lost.extend(
        source
            .shipped_nodes(place, "match_arm")
            .into_iter()
            .filter(|arm| {
                let ignored = arm
                    .child_by_field_name("pattern")
                    .is_some_and(|pattern| IGNORED.is_match(source.node_text(pattern)));

                let matched = arm.parent().and_then(|arms| arms.parent());
                ignored
                    && untold(arm.child_by_field_name("value"))
                    && is_read(matched.and_then(|matched| matched.child_by_field_name("value")))
            }),
    );

    lost
}

/// Whether the error `node` may hold is that of a read, and nobody has
/// logged it yet.
fn fails_in_a_read<'t>(source: &Source<'t>, imports: &Imports, node: Node<'t>) -> bool {
    if node.kind() == "identifier" {
        return source
            .bound_value(node)
            .is_some_and(|value| fails_in_a_read(source, imports, value));
    }

    match source.method_call(node) {
        Some(("inspect_err", _)) => false,
        Some((method, receiver)) => {
            let logs = node
                .child_by_field_name("arguments")
                .is_some_and(|arguments| source.node_text(arguments).contains("tracing::"));

            !logs && (READS.contains(&method) || fails_in_a_read(source, imports, receiver))
        }
        None => imports
            .called_path(source, node)
            .is_some_and(|path| READ_PATH.is_match(&path) && !path.ends_with(LOGGED)),
    }
}

/// Statements that end in `.ok()`.
pub(super) fn discarded<'t>(source: &Source<'t>, place: &Place<'_>) -> Vec<Node<'t>> {
    let mut calls = source.method_calls(place, "ok");
    calls.retain(|(call, receiver)| {
        let logged = source
            .method_call(*receiver)
            .is_some_and(|(before, _)| before == "inspect_err");

        is_statement(*call) && !logged && !MAY_BE_GONE.is_match(source.node_text(*receiver))
    });

    calls.into_iter().map(|(call, _)| call).collect()
}

fn is_statement(node: Node<'_>) -> bool {
    node.parent()
        .is_some_and(|parent| parent.kind() == "expression_statement")
}

//! What shipped code of some places may not name, one entry per rule. The
//! syntax tree has no types, so out of reach of all of them are code inside
//! a macro call and names a glob import brings. Each also misses:
//!
//! - `dialog-answers`: what [`dialog`] says.
//! - `discarded-result` and `lost-read-error`: what [`errors`] says.
//! - `error-as-text`: what [`error_text`] says.
//! - `exists-hides-failure`: `Path::is_file` and `Path::is_dir`, which hide a
//!   failure too. It takes `exists` without an argument on any value.
//! - `io-in-pure-crate`: I/O through another crate, such as `toolbox-fs` or
//!   jiff's clock, and methods such as `Path::exists`.
//! - `raw-focus`: whether a key or a click led to the call.

mod dialog;
mod error_text;
mod errors;

use tree_sitter::Node;

use super::excerpt;
use crate::finding::Finding;
use crate::source::{Place, Source};

const TABLE: [Refused; 7] = [
    Refused {
        rule: "dialog-answers",
        what: What::Nodes(dialog::shared_room),
        below: &["app/gui/src"],
        problem: "draws the answers right below a body that does not scroll.",
        why: "In a small window or with a large font the body pushes them out of sight.",
        fix: "Use `Modal::show_answered`, or `above_answers` below a part that must stay in sight.",
    },
    Refused {
        rule: "discarded-result",
        what: What::Nodes(errors::discarded),
        below: &["app/gui/src", "app/helper/src", "crates"],
        problem: "drops a failure.",
        why: "Neither the caller nor the log learns that it did not work.",
        fix: "Pass it on with `?`, log it, or add `// toolbox-lint: allow(discarded-result)` with why it does not matter.",
    },
    Refused {
        rule: "error-as-text",
        what: What::Nodes(error_text::texts),
        below: &["app/gui/src", "app/helper/src", "crates"],
        problem: "turns the error into text.",
        why: "The caller can neither tell the cases apart nor show the cause.",
        fix: "Give the function its own `thiserror` type and keep the error as its `#[source]`.",
    },
    Refused {
        rule: "exists-hides-failure",
        what: What::PathMethod("exists"),
        below: &["crates/system/src"],
        problem: "answers `false` for a lookup that failed.",
        why: "A file in a folder the user may not enter then counts as missing.",
        fix: "Use `try_exists` and decide what a failure means, or add `// toolbox-lint: allow(exists-hides-failure)` with why none can happen.",
    },
    Refused {
        rule: "io-in-pure-crate",
        what: What::Paths {
            functions: &["std::time::Instant::now", "std::time::SystemTime::now"],
            modules: &[
                "std::env",
                "std::fs",
                "std::net",
                "std::process",
                "std::thread",
            ],
        },
        below: &[
            "crates/core/src",
            "crates/plan/src",
            "crates/state/src",
            "crates/text/src",
        ],
        problem: "stands in a crate that does no I/O.",
        why: "Its answer then depends on more than its arguments, so a test needs a real system.",
        fix: "Read it in `toolbox-system` or `toolbox-services` and hand the value in.",
    },
    Refused {
        rule: "lost-read-error",
        what: What::Nodes(errors::lost_reads),
        below: &[
            "app/helper/src",
            "crates/cache/src",
            "crates/catalog/src",
            "crates/config/src",
            "crates/exec/src",
            "crates/fs/src",
            "crates/log/src",
            "crates/system/src",
        ],
        problem: "loses why the file access failed.",
        why: "Only `NotFound` says that nothing is there. Every other failure then passes for an answer.",
        fix: "Use `absent_as_none`, `?` or a log line, or add `// toolbox-lint: allow(lost-read-error)` with why every failure means the same.",
    },
    Refused {
        rule: "raw-focus",
        what: What::Method("request_focus"),
        below: &["app/gui/src"],
        problem: "does not say whether a key led here.",
        why: "After a key the focus then shows no mark, so the user does not see where it is.",
        fix: "Use `focus_as_keyboard` or `pass_focus` of the kit, or add `// toolbox-lint: allow(raw-focus)` with why no mark belongs there.",
    },
];

struct Refused {
    rule: &'static str,
    what: What,
    /// The folders the rule holds in.
    below: &'static [&'static str],
    /// Follows the refused code in the message.
    problem: &'static str,
    why: &'static str,
    fix: &'static str,
}

enum What {
    /// These functions, and these modules with all they hold.
    Paths {
        functions: &'static [&'static str],
        modules: &'static [&'static str],
    },
    /// The method of `Path` with this name, without an argument, called or
    /// handed on.
    PathMethod(&'static str),
    /// A call of the method with this name, on any value.
    Method(&'static str),
    Nodes(for<'t> fn(&Source<'t>, &Place<'_>) -> Vec<Node<'t>>),
}

impl What {
    fn find<'t>(&self, source: &Source<'t>, place: &Place<'_>) -> Vec<Node<'t>> {
        match self {
            Self::Paths { functions, modules } => paths(source, place, |path| {
                functions.contains(&path)
                    || modules.iter().any(|module| {
                        path.strip_prefix(module)
                            .is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
                    })
            }),
            Self::PathMethod(method) => {
                let mut nodes = paths(source, place, |path| {
                    path.strip_suffix(method)
                        .is_some_and(|owner| owner.ends_with("Path::"))
                });

                nodes.extend(
                    source
                        .shipped_nodes(place, "call_expression")
                        .into_iter()
                        .filter_map(|call| {
                            let name = call
                                .child_by_field_name("function")?
                                .child_by_field_name("field")?;

                            let arguments = call.child_by_field_name("arguments")?;
                            (source.node_text(name) == *method
                                && arguments.named_child_count() == 0)
                                .then_some(name)
                        }),
                );

                nodes
            }
            Self::Method(method) => source
                .method_calls(place, method)
                .into_iter()
                .map(|(call, _)| call)
                .collect(),
            Self::Nodes(find) => find(source, place),
        }
    }
}

pub fn names() -> impl Iterator<Item = &'static str> {
    TABLE.iter().map(|refused| refused.rule)
}

pub fn check(source: &Source<'_>, place: &Place<'_>, findings: &mut Vec<Finding>) {
    for refused in TABLE
        .iter()
        .filter(|refused| refused.below.iter().any(|folder| place.is_below(folder)))
    {
        findings.extend(refused.what.find(source, place).into_iter().map(|node| {
            let code = excerpt(source.node_text(node));
            let problem = format!("`{code}` {}", refused.problem);

            Finding::new(node.start_position(), refused.rule, problem, refused.why).fix(refused.fix)
        }));
    }
}

fn paths<'t>(
    source: &Source<'t>,
    place: &Place<'_>,
    refused: impl Fn(&str) -> bool,
) -> Vec<Node<'t>> {
    source
        .shipped_paths(place)
        .into_iter()
        .filter(|(_, path)| refused(path))
        .map(|(node, _)| node)
        .collect()
}

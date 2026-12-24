//! `glob-reexport`: a `use` with a visibility that ends in `*`. clippy's
//! `wildcard_imports` skips these, and its option for them would also
//! refuse `use super::*` in tests.

use crate::finding::Finding;
use crate::source::{Place, Source, ancestors};

pub(super) const RULE: &str = "glob-reexport";

pub fn check(source: &Source<'_>, place: &Place<'_>, findings: &mut Vec<Finding>) {
    for glob in source.shipped_nodes(place, "use_wildcard") {
        let exported = ancestors(glob)
            .find(|node| node.kind() == "use_declaration")
            .and_then(|item| item.named_child(0))
            .is_some_and(|first| first.kind() == "visibility_modifier");

        if !exported {
            continue;
        }

        findings.push(
            Finding::new(
                glob.start_position(),
                RULE,
                format!("`{}` re-exports by glob.", source.node_text(glob)),
                "A new item of the module becomes visible outside it without anyone deciding so.",
            )
            .fix("Name the items, as in `pub use table::{OPEN, SAVE};`."),
        );
    }
}

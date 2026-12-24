//! `deref-inheritance`: an `impl Deref`. A syntax rule cannot tell a smart
//! pointer from a wrapper that borrows another type's methods, so each one
//! says which it is. It cannot see a derived or macro-made `Deref`.

use crate::finding::Finding;
use crate::source::{Place, Source, last_segment};

pub(super) const RULE: &str = "deref-inheritance";

pub fn check(source: &Source<'_>, place: &Place<'_>, findings: &mut Vec<Finding>) {
    for item in source.shipped_nodes(place, "impl_item") {
        let is_deref = item
            .child_by_field_name("trait")
            .is_some_and(|name| last_segment(source.node_text(name)) == "Deref");

        if !is_deref {
            continue;
        }

        findings.push(
            Finding::new(
                item.start_position(),
                RULE,
                "`Deref` on a type of this repository.".to_owned(),
                "It hands out every method of the target, also those the wrapper exists to keep back.",
            )
            .fix("Write the few methods callers need, or add `// toolbox-lint: allow(deref-inheritance)` with why the type is a pointer to its target."),
        );
    }
}

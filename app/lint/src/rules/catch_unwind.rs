//! `catch-unwind`: a caught panic. It cannot see one caught through a glob
//! import, nor the `catch_unwind` of a future.

use crate::finding::Finding;
use crate::source::{Place, Source};

pub(super) const RULE: &str = "catch-unwind";

pub fn check(source: &Source<'_>, place: &Place<'_>, findings: &mut Vec<Finding>) {
    for call in source.shipped_calls(place, &["std::panic::catch_unwind"]) {
        findings.push(
            Finding::new(
                call.start_position(),
                RULE,
                "`catch_unwind` catches a panic.".to_owned(),
                "A panic is a bug, and code that goes on after one works with half-changed state.",
            )
            .fix("Return a `Result`, or add `// toolbox-lint: allow(catch-unwind)` with what the panic must not take down."),
        );
    }
}

//! `unbounded-channel`: a channel of tokio, crossbeam or the standard
//! library without a bound. It cannot see one made through a glob import or
//! a function value.

use crate::finding::Finding;
use crate::source::{Place, Source};

pub(super) const RULE: &str = "unbounded-channel";

const CHANNELS: [&str; 3] = [
    "tokio::sync::mpsc::unbounded_channel",
    "crossbeam_channel::unbounded",
    "std::sync::mpsc::channel",
];

pub fn check(source: &Source<'_>, place: &Place<'_>, findings: &mut Vec<Finding>) {
    for call in source.shipped_calls(place, &CHANNELS) {
        findings.push(
            Finding::new(
                call.start_position(),
                RULE,
                "A channel without a bound.".to_owned(),
                "A sender faster than its receiver fills the memory, and nothing slows it down.",
            )
            .fix("Give the channel a bound, or add `// toolbox-lint: allow(unbounded-channel)` with what keeps the queue short."),
        );
    }
}

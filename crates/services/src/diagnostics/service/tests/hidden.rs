use core::sync::atomic::AtomicBool;
use std::sync::Arc;

use toolbox_state::diagnostics::{Collector, Known, KnownUser, Outcome};
use toolbox_system::DiagnosticSource;

use super::super::DiagnosticsNote;
use super::{one, start};
use crate::diagnostics::DryRunTransport;

/// Its log names the user with a zero-width space inside, as text from a
/// device or a network could, and between a cursor move and a bell.
struct Split;

impl DiagnosticSource for Split {
    fn collect(&self, _collector: Collector, _cancel: &Arc<AtomicBool>) -> Option<Outcome> {
        Some(Outcome::Report(
            "login of a\u{200b}da\nby\u{1b}[5Cada\u{7}in\n".to_owned(),
        ))
    }

    fn known(&self) -> Known {
        Known {
            user: KnownUser::Named("ada".to_owned()),
            ..Known::default()
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_with_a_hidden_character_inside_is_redacted() {
    let (handle, mut heard) = start(Split, Arc::new(DryRunTransport));

    handle.send(one(Collector::Journal));

    let shareable = loop {
        if let DiagnosticsNote::Shareable(shareable) = heard.recv().await.expect("a report") {
            break shareable;
        }
    };

    assert_eq!(shareable.text(), "login of <user>\nby<user>in\n");
}

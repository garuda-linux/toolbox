use std::sync::Arc;

use toolbox_core::ChangeSet;
use toolbox_state::Snapshot;
use toolbox_state::diagnostics::{Known, Selection, redact};

use crate::command::{AppCommand, Command, DiagnosticsCommand};
use crate::diagnostics::Diagnostics;
use crate::page::PageId;
use crate::page_service::{Answer, Copied, PageService};

fn receive(service: &mut dyn PageService, command: &AppCommand) -> bool {
    service
        .receive(command, &ChangeSet::default(), &Snapshot::default())
        .is_taken()
}

/// Diagnostics needs nothing of App for its clicks, so App never runs one.
#[test]
fn every_diagnostics_click_is_the_services() {
    let mut diagnostics = Diagnostics::default();

    for command in [
        DiagnosticsCommand::Collect(Selection::All),
        DiagnosticsCommand::Cancel,
        DiagnosticsCommand::Upload(Arc::new(redact("report", &Known::default()))),
        DiagnosticsCommand::HideShare,
    ] {
        assert!(receive(&mut diagnostics, &AppCommand::Diagnostics(command)));
    }
}

/// The key is the fragment of the link, and every command is logged.
#[test]
fn a_copied_link_is_logged_without_its_key() {
    let copy = Command::App(AppCommand::Answer(Answer::Copy {
        text: Copied("https://bin.garudalinux.org/?abc#key".to_owned()),
        toast: "share-link-copied",
    }));

    assert_eq!(
        copy.for_log(),
        r#"App(Answer(Copy { text: Copied(36 bytes), toast: "share-link-copied" }))"#
    );
}

/// A page without refusals leaves the dismissal of another page alone.
#[test]
fn a_service_without_refusals_takes_no_dismissal() {
    let mut diagnostics = Diagnostics::default();

    assert!(!receive(
        &mut diagnostics,
        &AppCommand::DismissRefusal(PageId::Diagnostics)
    ));
}

use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_services::diagnostics::page::Page;
use toolbox_state::diagnostics::{Known, KnownUser, redact};

use super::{page, report};
use crate::diagnostics::Diagnostics;

fn naming(user: &str, plain: &str) -> Page {
    let known = Known {
        user: KnownUser::Named(user.to_owned()),
        ..Known::default()
    };

    Page {
        report: plain.to_owned(),
        shareable: Some(Arc::new(redact(plain, &known))),
        ..report()
    }
}

#[test]
fn the_question_shows_the_redacted_text_and_how_much_was_replaced() {
    let mut harness = page(naming("ada", "login of ada from 8.8.4.4\n"));

    harness.get_by_label("Share Report…").click();
    harness.run();

    let preview = harness
        .get_by_role_and_label(Role::MultilineTextInput, "The text that will be uploaded")
        .value()
        .unwrap_or_default();

    assert_eq!(preview, "login of <user> from <ip-1>\n");
    assert!(
        harness
            .query_by_label_contains("2 values that name you or this computer were replaced")
            .is_some()
    );
}

#[test]
fn the_question_says_when_the_user_name_was_not_replaced() {
    const UNREAD: &str = "Your user name could not be looked up, so it was not replaced.";
    let known = Known {
        user: KnownUser::Unread,
        ..Known::default()
    };

    let plain = "login of ada from 8.8.4.4\n";
    let mut harness = page(Page {
        report: plain.to_owned(),
        shareable: Some(Arc::new(redact(plain, &known))),
        ..report()
    });

    harness.get_by_label("Share Report…").click();
    harness.run();

    assert!(harness.query_by_label_contains(UNREAD).is_some());
    harness.snapshot("diagnostics/upload_user_unread_dark");

    let mut named = page(naming("ada", plain));
    named.get_by_label("Share Report…").click();
    named.run();

    assert!(named.query_by_label_contains(UNREAD).is_none());
}

/// Another start of the app can ask for a new report under the question.
#[test]
fn the_question_keeps_its_text_while_a_new_report_comes_in() {
    let mut harness = page(naming("ada", "login of ada\n"));

    harness.get_by_label("Share Report…").click();
    harness.run();

    for after in [Page::default(), naming("ada", "another report\n")] {
        harness.state_mut().fixture.services.diagnostics = Diagnostics::showing(after);
        harness.run();

        let preview = harness
            .get_by_role_and_label(Role::MultilineTextInput, "The text that will be uploaded")
            .value();

        assert_eq!(preview.as_deref(), Some("login of <user>\n"));
    }
}

#[test]
fn share_waits_for_the_redacted_text() {
    let harness = page(Page {
        shareable: None,
        ..report()
    });

    let share = harness.get_by_label("Share Report…");

    assert!(
        share.accesskit_node().is_disabled(),
        "the redacted report is not there yet"
    );
}

#[test]
fn the_search_counts_its_matches_in_the_text_to_upload() {
    let mut harness = page(naming("ada", "kernel: oops\nkernel: oops again\n"));

    harness.get_by_label("Share Report…").click();
    harness.run();
    harness.get_by_label("Search the text").click();
    harness.run();
    harness.get_by_label("Search the text").type_text("oops");
    harness.run();

    assert!(harness.query_by_label("1 of 2").is_some());

    harness.get_by_label("Next Match").click();
    harness.run();

    assert!(harness.query_by_label("2 of 2").is_some());
}

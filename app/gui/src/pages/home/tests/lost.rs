//! Saved changes that did not come back at start.

use egui_kittest::kittest::Queryable as _;
use toolbox_core::RestoreError;

use super::page;
use crate::command::{Command, HomeCommand};
use crate::pages::home::HomeProblem;
use crate::testing::PageFixture;

#[test]
fn lost_changes_are_named_until_dismissed() {
    let mut harness = page(PageFixture {
        problem: Some(HomeProblem::QueueLost(3)),
        ..PageFixture::default()
    });

    assert!(
        harness
            .query_by_label_contains("3 queued changes could not be restored")
            .is_some()
    );

    harness.get_by_label("Dismiss").click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(HomeCommand::DismissProblem)]
    );
}

/// One problem stands for the whole file then, so no count is told.
#[test]
fn a_queue_file_that_could_not_be_read_is_not_one_lost_change() {
    let gone = || RestoreError::UnknownDomain("gone".to_owned());

    assert_eq!(
        HomeProblem::of_queue(&[RestoreError::Version(9)]),
        Some(HomeProblem::QueueUnread)
    );
    assert_eq!(
        HomeProblem::of_queue(&[gone(), gone()]),
        Some(HomeProblem::QueueLost(2))
    );
    assert_eq!(HomeProblem::of_queue(&[]), None);

    let harness = page(PageFixture {
        problem: Some(HomeProblem::QueueUnread),
        ..PageFixture::default()
    });

    assert!(
        harness
            .query_by_label_contains("The queued changes could not be read")
            .is_some()
    );
}

#[test]
fn a_whole_queue_says_nothing() {
    let harness = page(PageFixture::default());

    assert!(
        harness
            .query_by_label_contains("could not be restored")
            .is_none()
    );
}

#[test]
fn a_queue_held_by_a_terminal_says_it_was_not_loaded() {
    let harness = page(PageFixture {
        problem: Some(HomeProblem::QueueHeld),
        ..PageFixture::default()
    });

    assert!(
        harness
            .query_by_label_contains("queue apply runs in a terminal")
            .is_some()
    );
}

#[test]
fn a_damaged_settings_file_is_named() {
    let harness = page(PageFixture {
        problem: Some(HomeProblem::SettingsBroken(
            "/home/ada/.config/garuda-toolbox/settings.toml".into(),
        )),
        ..PageFixture::default()
    });

    assert!(
        harness
            .query_by_label_contains("garuda-toolbox/settings.toml could be read")
            .is_some()
    );
}

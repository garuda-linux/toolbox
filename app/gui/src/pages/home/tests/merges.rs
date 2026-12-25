use std::path::PathBuf;
use std::sync::Arc;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::SnapshotResults;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::merges::{choice, mark};
use toolbox_gui_kit::Loadable;
use toolbox_plan::{ConfigText, MergeCopy, Resolution};
use toolbox_services::programs::Programs;
use toolbox_system::MergePair;
use toolbox_system::testing::packages::PACMAN_CONF;

use super::{Shown, page, status};
use crate::command::{Command, HomeCommand};
use crate::testing::PageFixture;

const COPY: &str = "/etc/pacman.conf.pacnew";

/// The file in use: the capture with `Color` commented out, so the `.pacnew`
/// turns it back on.
fn current() -> String {
    PACMAN_CONF.replacen("\nColor\n", "\n#Color\n", 1)
}

pub(super) fn pair(current: Option<String>) -> MergePair {
    MergePair {
        copy: MergeCopy::new(COPY).unwrap(),
        copied: Ok(ConfigText::new(PACMAN_CONF).unwrap()),
        current: Ok(current.map(|text| ConfigText::new(text).unwrap())),
    }
}

fn waiting(pairs: Vec<MergePair>) -> PageFixture {
    let mut status = status();
    status.merges = Ok(pairs
        .iter()
        .map(|pair| PathBuf::from(pair.copy.as_str()))
        .collect());

    let mut fixture = PageFixture {
        status: Some(Loadable::Loaded(Arc::new(status))),
        ..PageFixture::default()
    };

    fixture.services.home.merges_mut().set_pairs(pairs);
    fixture
}

pub(super) fn opened(pairs: Vec<MergePair>) -> Shown {
    let mut harness = page(waiting(pairs));

    harness
        .get_by_role_and_label(Role::Button, "Review…")
        .click();
    harness.run();
    harness
}

fn merge(resolution: Resolution) -> Command {
    Command::from(HomeCommand::Merge {
        copy: MergeCopy::new(COPY).unwrap(),
        choice: Some(choice(resolution, PACMAN_CONF)),
    })
}

#[test]
fn review_reads_the_files_and_opens_the_dialog() {
    let harness = opened(vec![pair(Some(current()))]);

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(HomeCommand::ReadMerges)]
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Configuration Files to Merge")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "/etc/pacman.conf")
            .is_some()
    );
}

pub(super) fn click(harness: &mut Shown, role: Role, label: &str) {
    harness.get_by_role_and_label(role, label).click();
    harness.run();
}

#[test]
fn the_whole_new_file_is_queued_with_the_marks_of_both() {
    let mut harness = opened(vec![pair(Some(current()))]);
    harness.state().fixture.sent();

    click(&mut harness, Role::Button, "Take All");
    click(&mut harness, Role::Button, "Queue the Merge");

    let current = current();
    assert_eq!(
        harness.state().fixture.sent(),
        [merge(Resolution::TakeCopy {
            current: Some(mark(&current))
        })]
    );
}

#[test]
fn taking_the_one_change_takes_the_whole_copy() {
    let mut harness = opened(vec![pair(Some(current()))]);
    harness.state().fixture.sent();

    click(&mut harness, Role::RadioButton, "Take New");
    assert!(harness.query_by_label("1 of 1 change taken").is_some());
    click(&mut harness, Role::Button, "Queue the Merge");

    let current = current();
    assert_eq!(
        harness.state().fixture.sent(),
        [merge(Resolution::TakeCopy {
            current: Some(mark(&current))
        })]
    );
}

/// Every change starts on the file in use, so the merge without a pick
/// keeps that file and only removes the copy.
#[test]
fn a_merge_without_a_pick_keeps_the_file_in_use() {
    let mut harness = opened(vec![pair(Some(current()))]);
    harness.state().fixture.sent();

    assert!(harness.query_by_label("0 of 1 change taken").is_some());
    click(&mut harness, Role::Button, "Queue the Merge");

    let current = current();
    assert_eq!(
        harness.state().fixture.sent(),
        [merge(Resolution::KeepCurrent {
            current: Some(mark(&current))
        })]
    );
}

#[test]
fn the_two_files_stand_side_by_side_under_their_names() {
    let harness = opened(vec![pair(Some(current()))]);

    let current = harness.get_by_label("Current File").rect();
    let new = harness.get_by_label("New File").rect();
    let keep = harness
        .get_by_role_and_label(Role::RadioButton, "Keep Current")
        .rect();

    let take = harness
        .get_by_role_and_label(Role::RadioButton, "Take New")
        .rect();

    assert!(keep.right() <= take.left(), "the sides of a change");
    assert!(keep.x_range().contains(current.center().x));
    assert!(take.x_range().contains(new.center().x));
}

#[test]
fn a_copy_without_its_file_offers_to_take_its_place() {
    let mut harness = opened(vec![pair(None)]);
    harness.state().fixture.sent();

    assert!(harness.query_by_label_contains("is gone").is_some());

    harness
        .get_by_role_and_label(Role::Button, "Use New File")
        .click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [merge(Resolution::TakeCopy { current: None })]
    );
}

#[test]
fn a_copy_equal_to_the_file_can_only_go() {
    let harness = opened(vec![pair(Some(PACMAN_CONF.to_owned()))]);

    assert!(harness.query_by_label_contains("the same as").is_some());
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Use New File")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Remove the Copy")
            .is_some()
    );
}

#[test]
fn the_dialog_in_dark_and_light() {
    let mut harness = opened(vec![pair(Some(current()))]);

    harness
        .get_by_role_and_label(Role::RadioButton, "Take New")
        .click();
    harness.run();

    let mut results = SnapshotResults::new();
    results.add(harness.try_snapshot("home/merges_dark"));

    harness.ctx.set_theme(Theme::Light);
    harness.run();
    results.add(harness.try_snapshot("home/merges_light"));
}

#[test]
fn the_card_offers_review_and_meld() {
    let mut fixture = waiting(vec![pair(Some(current()))]);
    fixture
        .services
        .home
        .set_programs(Programs::found(|_| true));

    let mut harness = page(fixture);
    harness
        .get_by_role_and_label(Role::Button, "Review…")
        .scroll_to_me();
    harness.run();

    harness.snapshot("home/merges_card_dark");
    assert!(
        harness
            .query_by_label("More actions for Configuration files to merge")
            .is_some()
    );
}

#[test]
fn closing_the_dialog_stops_its_read() {
    let mut harness = opened(vec![pair(Some(current()))]);
    harness.state().fixture.sent();

    harness.query_all_by_label("Close").last().unwrap().click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(HomeCommand::CloseMerges)]
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Configuration Files to Merge")
            .is_none()
    );
}

/// The answers end the dialog, whatever the length of the comparison
/// above them, and the dialog takes the window.
#[test]
fn the_answers_stand_at_the_foot_of_a_dialog_as_large_as_the_window() {
    let harness = opened(vec![pair(Some(current()))]);
    let window = harness.ctx.content_rect();

    let cancel = harness.get_by_role_and_label(Role::Button, "Cancel").rect();
    let queue = harness
        .get_by_role_and_label(Role::Button, "Queue the Merge")
        .rect();

    assert!(
        (cancel.center().y - queue.center().y).abs() < 1.0,
        "Cancel centre {} and Queue the Merge centre {}",
        cancel.center().y,
        queue.center().y
    );
    assert!(
        window.bottom() - cancel.bottom() < 60.0,
        "Cancel ends at {}, the window at {}",
        cancel.bottom(),
        window.bottom()
    );
    assert!(
        window.right() - cancel.right() < 60.0,
        "Cancel ends at {}, the window at {}",
        cancel.right(),
        window.right()
    );
}

/// pacdiff-merge stops at once without meld, so the menu that offers it
/// is gone while meld is missing.
#[test]
fn the_card_offers_no_meld_while_meld_is_missing() {
    let mut fixture = waiting(vec![pair(Some(current()))]);
    fixture.services.home.set_programs(Programs::found(|path| {
        path != std::path::Path::new("/usr/bin/meld")
    }));

    let harness = page(fixture);

    assert!(harness.query_by_label("Review…").is_some());
    assert!(
        harness
            .query_by_label("More actions for Configuration files to merge")
            .is_none()
    );
}

/// A long line of a file scrolls sideways in the diff instead of widening
/// the dialog past its title bar. The capture's `#Color` line is made 300
/// characters long.
#[test]
fn a_long_line_keeps_the_dialog_at_its_width() {
    let dialog = |current: String| {
        let harness = opened(vec![pair(Some(current))]);
        harness
            .get_by_role_and_label(Role::Button, "Cancel")
            .rect()
            .x_range()
    };

    let long = current().replacen("\n#Color\n", &format!("\n#Color {}\n", "x".repeat(300)), 1);

    assert_eq!(dialog(long), dialog(current()));
}

/// A few lines and one answer need no window-sized dialog.
#[test]
fn a_copy_without_a_comparison_opens_a_small_dialog() {
    let mut results = SnapshotResults::new();
    for (current, answer, picture) in [
        (None, "Use New File", "home/merges_gone_dark"),
        (
            Some(PACMAN_CONF.to_owned()),
            "Remove the Copy",
            "home/merges_same_dark",
        ),
    ] {
        let mut harness = opened(vec![pair(current)]);
        results.add(harness.try_snapshot(picture));
        let window = harness.ctx.content_rect();
        let close = harness.get_by_role_and_label(Role::Button, "Close").rect();
        let answer = harness.get_by_role_and_label(Role::Button, answer).rect();

        let tall = answer.bottom() - close.top();
        assert!(
            tall < window.height() / 2.0 && window.right() - close.right() > window.width() / 10.0,
            "the dialog runs from {close:?} to {answer:?} in a window of {window:?}"
        );
    }
}

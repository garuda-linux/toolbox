//! A failed first read of the system: a banner above the assistant.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_catalog::SectionId;

use super::{Shown, page_on, sent, shows};
use crate::command::{AppCommand, Command};
use crate::pages::setup::Stage;
use crate::snapshot::SnapshotRead;
use crate::testing::PageFixture;

const FAILED: &str = "The system could not be read";

fn failed_at(stage: Stage) -> Shown {
    let fixture = PageFixture {
        probed: false,
        snapshot_read: SnapshotRead::FirstFailed,
        ..PageFixture::default()
    };

    page_on(fixture, stage)
}

#[test]
fn a_failed_first_read_shows_a_banner_above_a_step() {
    let harness = failed_at(Stage::Step(SectionId::new("audio").unwrap()));

    let banner = harness.get_by_label(FAILED).rect();
    let row = harness.get_by_role_and_label(Role::ListItem, "Strawberry Player");
    assert!(row.rect().top() > banner.bottom());
}

#[test]
fn read_again_on_the_banner_reads_the_system() {
    let mut harness = failed_at(Stage::Welcome);
    harness
        .get_by_role_and_label(Role::Button, "Read Again")
        .click();
    harness.run();

    assert_eq!(sent(&harness), [Command::from(AppCommand::ReadSystem)]);
}

#[test]
fn a_good_read_takes_the_banner_away() {
    let mut harness = failed_at(Stage::Welcome);
    assert!(shows(&harness, FAILED));

    harness.state_mut().fixture.snapshot_read = SnapshotRead::Idle;
    harness.state_mut().fixture.probed = true;
    harness.run();

    assert!(!shows(&harness, FAILED));
}

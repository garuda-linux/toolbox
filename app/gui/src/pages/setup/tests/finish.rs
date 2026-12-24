//! The footer's keys, a step that went away and the success page.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_catalog::SectionId;
use toolbox_core::ChangeSet;
use toolbox_core::domains::Packages;
use toolbox_core::testing::Queue as _;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;

use super::{WELCOME_NOTE, page, page_on, shows, strawberry, succeeded};
use crate::pages::Plans;
use crate::pages::setup::Stage;
use crate::testing::PageFixture;

#[test]
fn the_keys_are_the_tooltips_of_back_and_next() {
    let mut harness = page(
        strawberry(),
        Plans::default(),
        Stage::Step(SectionId::new("audio").unwrap()),
    );

    assert!(!shows(&harness, "Alt+Right"), "a hint under the buttons");

    harness.get_by_label("Next").hover();
    harness.run_steps(30);
    assert!(harness.query_by_label("Alt+Right").is_some());

    harness.get_by_label("Back").hover();
    harness.run_steps(30);
    assert!(harness.query_by_label("Alt+Left").is_some());
}

#[test]
fn a_step_that_no_longer_lists_starts_over_at_the_welcome() {
    let harness = page(
        ChangeSet::default(),
        Plans::default(),
        Stage::Step(SectionId::new("gone").unwrap()),
    );

    assert!(shows(&harness, WELCOME_NOTE));
}

#[test]
fn the_success_page_names_what_the_apply_installed() {
    let mut harness = page(strawberry(), Plans::default(), Stage::Summary);

    let fixture = &mut harness.state_mut().fixture;
    fixture.changes = ChangeSet::default();
    fixture.revision += 1;
    fixture.plans = succeeded();
    harness.run();

    assert!(shows(&harness, "Done"));
    assert!(shows(&harness, "Apps installed: 1"));
    assert!(shows(&harness, "Strawberry Player"));
}

#[test]
fn the_success_page_links_to_the_forum_and_the_wikis() {
    let harness = page(ChangeSet::default(), Plans::default(), Stage::Success);

    for name in ["Garuda forum", "Garuda Linux wiki", "Arch Linux wiki"] {
        assert!(
            harness.query_by_role_and_label(Role::Link, name).is_some(),
            "{name} is no link"
        );
    }
}

#[test]
fn finish_without_picks_after_an_apply_recommends_no_restart() {
    let mut harness = page(strawberry(), succeeded(), Stage::Summary);
    let fixture = &mut harness.state_mut().fixture;
    fixture.changes = ChangeSet::default();
    fixture.revision += 1;
    harness.run();
    assert!(shows(&harness, "A restart is recommended"));

    harness.get_by_label("Finish Setup").click();
    harness.run();
    harness.state_mut().page.stage = Stage::Summary;
    harness.run();
    harness.get_by_label("Finish").click();
    harness.run();

    assert!(shows(&harness, "Done"));
    assert!(!shows(&harness, "A restart is recommended"));
    assert!(!shows(&harness, "Apps installed"));
}

/// The queue's bar is hidden on the page, so a change of another page would
/// go unseen behind a "ready to go".
#[test]
fn finish_without_picks_names_the_changes_that_still_wait() {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(
        PackageName::new("cowsay").unwrap(),
        Toggle::On,
        &Snapshot::default(),
    );

    let mut harness = page(changes, Plans::default(), Stage::Summary);
    harness.get_by_label("Finish").click();
    harness.run();

    assert!(shows(&harness, "Changes that still wait: 1"));
    assert!(shows(&harness, "Install cowsay"));
    assert!(!shows(&harness, "ready to go"));
    harness.snapshot("setup/waiting_dark");

    // While they are applied they are no longer only queued.
    harness.state_mut().fixture.busy = true;
    harness.run();
    assert!(!shows(&harness, "Changes that still wait: 1"));
}

fn finished(busy: bool) -> PageFixture {
    PageFixture {
        plans: succeeded(),
        busy,
        ..PageFixture::default()
    }
}

/// A restart in the middle of a run can leave the system unbootable.
#[test]
fn restart_waits_while_a_plan_runs() {
    for busy in [true, false] {
        let harness = page_on(finished(busy), Stage::Summary);
        let restart = harness.get_by_label("Restart…").accesskit_node();

        assert_eq!(restart.is_disabled(), busy);
    }
}

#[test]
fn a_plan_that_starts_closes_the_restart_question() {
    let mut harness = page_on(finished(false), Stage::Summary);
    harness.get_by_label("Restart…").click();
    harness.run();
    assert!(shows(&harness, "Restart Now?"));

    harness.state_mut().fixture.busy = true;
    harness.run();

    assert!(!shows(&harness, "Restart Now?"));
}

mod finish;
mod first_read;

use std::path::Path;

use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::ChangeSet;
use toolbox_core::domains::Packages;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::console::ending::Ending;
use toolbox_core::testing::Queue as _;
use toolbox_gui_kit::widgets::ButtonKind;
use toolbox_plan::{PackageName, Toggle};

use super::{SetupPage, Stage};
use crate::catalogs::Catalogs;
use crate::command::{Command, HomeCommand, UiCommand};
use crate::pages::{LastPlan, Plans};
use crate::testing::{PageFixture, PageState, button_kind};

const WELCOME_NOTE: &str = "Nothing is installed until you apply your choices at the end. Apps that are on the system already say Installed, and Remove on their row takes them away.";

type Shown = Harness<'static, PageState<SetupPage>>;

fn page(changes: ChangeSet, plans: Plans, stage: Stage) -> Shown {
    let fixture = PageFixture {
        changes,
        plans,
        ..PageFixture::default()
    };

    page_on(fixture, stage)
}

/// The assistant at `stage` with the shipped catalogs on what `fixture`
/// holds besides.
fn page_on(fixture: PageFixture, stage: Stage) -> Shown {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog");
    let start = SetupPage {
        stage,
        review_at: Some(0),
        ..SetupPage::default()
    };

    let mut harness = PageFixture {
        catalogs: Catalogs::load(&dir),
        ..fixture
    }
    .harness(start);

    harness.run();
    harness
}

fn first() -> Shown {
    page(ChangeSet::default(), Plans::default(), Stage::Welcome)
}

fn sent(harness: &Shown) -> Vec<Command> {
    harness.state().fixture.sent()
}

fn shows(harness: &Shown, label: &str) -> bool {
    harness.query_all_by_label_contains(label).next().is_some()
}

fn succeeded() -> Plans {
    Plans {
        finished: 1,
        last: Some(LastPlan {
            end: PlanEnd::Succeeded,
            ending: Ending::Applied,
        }),
        ..Plans::default()
    }
}

fn strawberry() -> ChangeSet {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(
        PackageName::new("strawberry").unwrap(),
        Toggle::On,
        &toolbox_state::Snapshot::default(),
    );
    changes
}

#[test]
fn next_opens_the_first_step_from_the_welcome() {
    let mut harness = first();

    assert!(shows(&harness, WELCOME_NOTE));

    harness.get_by_label("Next").click();
    harness.run();

    assert!(shows(&harness, "Step 1 of 16: Audio"));
    assert!(shows(&harness, "Strawberry Player"));
}

#[test]
fn a_thin_bar_says_which_step_of_how_many_shows() {
    let mut harness = first();
    let bar = harness.get_by_role(Role::ProgressIndicator);
    assert_eq!(bar.accesskit_node().numeric_value(), Some(0.0_f64));
    assert!(bar.rect().height() < 8.0, "{:?}", bar.rect());

    harness.get_by_label("Next").click();
    harness.run();
    harness.get_by_label("Next").click();
    harness.run();

    let second = harness.get_by_role_and_label(Role::ProgressIndicator, "Step 2 of 16");
    assert_eq!(second.accesskit_node().numeric_value(), Some(2.0_f64));
    assert_eq!(second.accesskit_node().max_numeric_value(), Some(16.0_f64));
}

#[test]
fn alt_and_the_arrows_move_between_the_steps() {
    let mut harness = first();

    for _ in 0_u8..2 {
        harness.key_press_modifiers(Modifiers::ALT, Key::ArrowRight);
        harness.run();
    }

    assert!(shows(&harness, "Step 2 of 16"));

    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowLeft);
    harness.run();

    assert!(shows(&harness, "Step 1 of 16"));
}

#[test]
fn the_list_jumps_to_the_summary_and_finish_without_picks_shows_success() {
    let mut harness = first();

    harness
        .get_by_role_and_label(Role::ComboBox, "Go to step")
        .click();
    harness.run();
    harness.get_by_label("Summary").scroll_to_me();
    harness.run();
    harness.get_by_label("Summary").click();
    harness.run();

    assert!(shows(&harness, "You picked nothing"));

    harness.get_by_label("Finish").click();
    harness.run();

    assert!(shows(&harness, "Done"));
    assert_eq!(sent(&harness), [Command::from(HomeCommand::SetupFinished)]);
}

#[test]
fn the_summary_names_the_picks_and_opens_the_review() {
    let mut harness = page(strawberry(), Plans::default(), Stage::Summary);

    assert!(shows(&harness, "Apps to install: 1"));
    assert!(shows(&harness, "Strawberry Player"));

    harness.get_by_label("Review and Apply").click();
    harness.run();

    assert_eq!(sent(&harness), [Command::from(UiCommand::ReviewChanges)]);
}

#[test]
fn a_summary_frame_with_the_same_inputs_builds_no_picks_and_no_stages() {
    let mut harness = page(strawberry(), Plans::default(), Stage::Summary);
    let picks = harness.state().page.picks.builds();
    let stages = harness.state().page.stages.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.picks.builds(), picks);
    assert_eq!(harness.state().page.stages.builds(), stages);
}

#[test]
fn an_apply_that_worked_shows_the_success_page() {
    let harness = page(ChangeSet::default(), succeeded(), Stage::Summary);

    assert!(shows(&harness, "Done"));
    assert!(shows(&harness, "Finish Setup"));
    assert!(shows(&harness, "A restart is recommended"));
    assert_eq!(button_kind(&harness, "Restart…"), ButtonKind::Primary);
}

fn leads_with_finish_and_no_restart(harness: &Shown) {
    assert!(!shows(harness, "A restart is recommended"));
    assert!(harness.query_by_label("Restart…").is_none());
    assert_eq!(button_kind(harness, "Finish Setup"), ButtonKind::Primary);
}

#[test]
fn a_test_run_does_not_call_the_system_ready() {
    let plans = Plans {
        finished: 1,
        last: Some(LastPlan {
            end: PlanEnd::Succeeded,
            ending: Ending::Tested,
        }),
        ..Plans::default()
    };

    let harness = page(ChangeSet::default(), plans, Stage::Summary);

    assert!(shows(&harness, "Done"));
    assert!(shows(
        &harness,
        "Test mode: nothing was installed or changed."
    ));
    assert!(!shows(&harness, "ready to go"));
    leads_with_finish_and_no_restart(&harness);
}

#[test]
fn a_run_with_nothing_to_do_does_not_call_the_system_ready() {
    let plans = Plans {
        finished: 1,
        last: Some(LastPlan {
            end: PlanEnd::Succeeded,
            ending: Ending::Nothing,
        }),
        ..Plans::default()
    };

    let harness = page(ChangeSet::default(), plans, Stage::Summary);

    assert!(shows(
        &harness,
        "Everything you picked was already in place."
    ));
    assert!(!shows(&harness, "ready to go"));
    leads_with_finish_and_no_restart(&harness);
}

#[test]
fn the_summary_rows_keep_their_padding_from_the_card_edge() {
    let harness = page(strawberry(), Plans::default(), Stage::Summary);

    // The bar under the page names the stage too, nearer the middle.
    let edge = harness
        .get_all_by_label("Summary")
        .map(|node| node.rect().left())
        .fold(f32::INFINITY, f32::min);

    let name = harness.get_by_label("Strawberry Player").rect().left();

    let padding = toolbox_gui_kit::tokens::current(&harness.ctx)
        .sizes
        .row_padding
        .x;

    assert!(
        name - edge >= padding,
        "the name sits {} px from the card edge",
        name - edge
    );
}

#[test]
fn back_and_next_stay_at_the_bottom_of_the_page() {
    let harness = first();
    let window = harness.ctx.content_rect();
    let next = harness.get_by_label("Next").rect();
    let padding = f32::from(
        toolbox_gui_kit::tokens::current(&harness.ctx)
            .sizes
            .page_padding
            .bottom,
    );

    // No line lies between Next and the page padding.
    let room = window.bottom() - padding - next.bottom();
    assert!(
        (0.0..40.0).contains(&room),
        "Next ends at {} in a page ending at {}",
        next.bottom(),
        window.bottom(),
    );
}

#[test]
fn a_step_names_its_category_once() {
    let mut harness = first();
    harness.get_by_label("Next").click();
    harness.run();

    assert!(shows(&harness, "Step 1 of 16: Audio"));
    let texts: Vec<Role> = harness
        .query_all_by_label("Audio")
        .map(|node| node.accesskit_node().role())
        .filter(|role| matches!(role, Role::Label | Role::Heading))
        .collect();

    assert_eq!(texts, [], "a heading repeats the category");
}

#[test]
fn tab_takes_back_the_step_list_and_next_from_left_to_right() {
    let mut harness = first();
    harness.get_by_label("Next").click();
    harness.run();

    harness.get_by_label("Back").focus();
    harness.run();
    let mut order = Vec::new();
    for _ in 0_u8..2 {
        harness.key_press(Key::Tab);
        harness.run();
        order.extend(toolbox_gui_kit::testing::focused(&harness));
    }

    assert_eq!(order, ["Go to step", "Next"]);
}

#[test]
fn shift_tab_from_the_footer_scrolls_the_last_control_of_the_step_into_view() {
    let mut harness = first();
    harness.get_by_label("Next").click();
    harness.run();

    let back = harness.get_by_label("Back");
    let footer = back.rect().top();
    back.focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();

    let id = harness.ctx.memory(egui::Memory::focused).expect("a focus");
    let reached = harness.ctx.read_response(id).expect("a control").rect;
    assert!(
        reached.top() > 0.0 && reached.bottom() < footer,
        "{reached:?} over {footer}"
    );
}

#[test]
fn the_step_list_is_centred_under_the_page_whatever_next_says() {
    let harness = page(strawberry(), Plans::default(), Stage::Summary);
    let list = harness
        .get_by_role_and_label(Role::ComboBox, "Go to step")
        .rect();

    let bar = harness.get_by_role(Role::ProgressIndicator).rect();

    assert!(
        (list.center().x - bar.center().x).abs() < 1.0,
        "the list's centre is at {} but the page's at {}",
        list.center().x,
        bar.center().x,
    );
}

#[test]
fn reopening_the_review_after_the_apply_still_leads_to_success() {
    let mut harness = page(strawberry(), succeeded(), Stage::Summary);

    harness.get_by_label("Review and Apply").click();
    harness.run();
    harness.state_mut().fixture.changes = ChangeSet::default();
    harness.run();

    assert!(shows(&harness, "Done"));
}

#[test]
fn every_title_of_a_stage_is_a_heading_for_screen_readers() {
    let mut harness = first();
    harness.get_by_label("Next").click();
    harness.run();
    let _step = harness.get_by_role_and_label(Role::Heading, "Step 1 of 16: Audio");

    for (stage, title) in [(Stage::Summary, "Summary"), (Stage::Success, "Done")] {
        let shown = page(ChangeSet::default(), Plans::default(), stage);
        let _title = shown.get_by_role_and_label(Role::Heading, title);
    }
}

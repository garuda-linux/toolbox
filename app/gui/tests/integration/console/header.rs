use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_gui::App;
use toolbox_plan::protocol::Outcome;

use super::settle::{Gate, SETTLE, wait_for};
use super::{FIREFOX, JAVA, app, finished_script, succeeding_script, unfocus};
use crate::common::{SMALLEST, pane};

#[test]
fn the_queued_count_is_centred_on_review_and_apply() {
    let (mut harness, _runtime) = app(succeeding_script(), JAVA);
    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, "All changes applied");

    // A plan that applied leaves the queue as it was here, so the count,
    // Review and Apply stay in the header.
    let count = harness.get_by_label("1 change queued").rect();
    let review = harness.get_by_label("Review").rect();

    assert!(
        (count.center().y - review.center().y).abs() < 0.5,
        "the count's middle is at {}, Review's at {}",
        count.center().y,
        review.center().y
    );
}

/// While the list is shut the sheet alone rises to the top, so a list
/// opened again from its header would paint under it.
#[test]
fn the_queue_list_opened_again_paints_above_the_console() {
    let (mut harness, _runtime) = app(succeeding_script(), JAVA);
    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, "All changes applied");

    for toggle in ["Review", "Hide", "Review"] {
        harness.get_by_label(toggle).click();
        harness.run_steps(SETTLE);
    }

    let title = harness.get_by_label("Queued Changes").rect().center();
    let list = harness.ctx.layer_id_at(title).expect("the list's layer");
    let painted: Vec<egui::LayerId> = harness.ctx.memory(|memory| memory.layer_ids().collect());
    let at = |layer| painted.iter().position(|painted| *painted == layer);

    assert!(
        at(list) > at(toolbox_gui::testing::console_layer()),
        "the list paints before the Console: {painted:?}"
    );
}

/// The status mark and its word share the middle of the buttons beside
/// them, not the title's line.
#[test]
fn the_status_word_is_centred_on_review_and_apply() {
    let (mut harness, _runtime) = app(succeeding_script(), JAVA);
    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, "All changes applied");

    let status = harness.get_by_label("All changes applied").rect();
    let review = harness.get_by_label("Review").rect();

    assert!(
        (status.center().y - review.center().y).abs() < 0.5,
        "the status word's middle is at {}, Review's at {}",
        status.center().y,
        review.center().y
    );
}

#[test]
fn a_long_ending_leaves_the_sheet_its_width() {
    let (mut harness, _runtime) = app("exit 126".to_owned(), FIREFOX);
    harness.set_size(egui::vec2(820.0, 720.0));
    harness.run_steps(SETTLE);
    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, "The changes could not be applied");
    harness.run_steps(SETTLE);

    assert_close_in_sheet(&harness, ("Console", "Hide the Console"), "after a failure");

    let status = harness
        .get_by_label("The changes could not be applied")
        .rect();

    let count = harness.get_by_label("1 change queued").rect();
    assert!(status.right() < count.left(), "{status:?} {count:?}");
}

#[test]
fn the_smallest_window_holds_the_header_in_german() {
    let gate = Gate::new();
    let (mut harness, _runtime) = app(format!("{}; exit 126", gate.wait()), JAVA);
    let german = ("Konsole", "Konsole ausblenden");
    toolbox_gui::i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
    harness.set_size(SMALLEST.into());
    harness.run_steps(SETTLE);
    harness.get_by_label("Übernehmen").click();
    wait_for(&mut harness, german.1);
    assert_close_in_sheet(&harness, german, "while it runs");

    gate.open();
    wait_for(
        &mut harness,
        "Die Änderungen konnten nicht übernommen werden",
    );
    assert_close_in_sheet(&harness, german, "after a failure");
}

fn assert_close_in_sheet(
    harness: &Harness<'static, App>,
    (console, hide): (&str, &str),
    when: &str,
) {
    let close = harness.get_by_label(hide).rect();
    let sheet = pane(harness, console).expect("open");
    let edge = harness.ctx.content_rect().right();
    let padding = toolbox_gui_kit::tokens::current(&harness.ctx)
        .sizes
        .sheet_padding;

    assert!(
        close.right() <= edge - f32::from(padding.right) + 0.5,
        "{when}: {close:?} leaves {sheet:?}"
    );
}

/// The queue's buttons go under the state before they cut it to a few
/// letters.
#[test]
fn the_smallest_window_keeps_the_state_of_a_stopped_run_readable() {
    let (mut harness, _runtime) = app(finished_script(Outcome::Cancelled), JAVA);
    harness.set_size(SMALLEST.into());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::B);
    harness.run_steps(SETTLE);
    harness.get_by_label("Apply").click();
    harness.step();
    let stopped = "Stopped, not all changes were applied";
    wait_for(&mut harness, stopped);
    unfocus(&mut harness);
    harness.run_steps(SETTLE);
    harness.snapshot("console/stopped_smallest");

    let state = harness.get_by_label(stopped).rect();
    let apply = harness.get_by_label("Apply").rect();
    assert!(state.width() >= 90.0, "the state is cut to {state:?}");
    assert!(apply.top() > state.bottom(), "{apply:?} beside {state:?}");
}

/// A stop is the user's own, so nothing shows it as an error.
#[test]
fn a_stopped_run_is_told_without_an_error() {
    let (mut harness, _runtime) = app(finished_script(Outcome::Cancelled), JAVA);
    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, "Stopped, not all changes were applied");
    unfocus(&mut harness);
    harness.snapshot("console/stopped_dark");

    toolbox_gui::i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
    harness.run();
    harness.snapshot("console/stopped_german");
}

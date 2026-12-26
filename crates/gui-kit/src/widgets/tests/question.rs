use egui::accesskit::Role;
use egui::{Id, Key};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::super::{Asked, ButtonKind, Question, confirm_buttons_why, question};
use crate::testing::harness;

/// What the question under test answered, and whether it is still asked.
#[derive(Debug)]
struct Asking {
    open: bool,
    answer: Asked,
}

fn asking() -> Harness<'static, Asking> {
    let state = Asking {
        open: true,
        answer: Asked::Open,
    };

    let mut harness = harness(800.0, 600.0).build_ui_state(
        |ui, asking: &mut Asking| {
            if !asking.open {
                return;
            }

            let texts = Question::danger(
                "Remove all changes",
                "Close",
                "Remove all 3 queued changes?",
                "Keep",
                "Remove all",
            );

            let answer = question(ui.ctx(), Id::unique("question"), texts);
            if answer.is_done() {
                asking.answer = answer;
                asking.open = false;
            }
        },
        state,
    );

    harness.run();
    harness
}

#[test]
fn the_question_shows_its_title_and_body() {
    let harness = asking();

    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Remove all changes")
            .is_some()
    );
    assert!(
        harness
            .query_by_label("Remove all 3 queued changes?")
            .is_some()
    );
}

#[test]
fn confirm_confirms_and_ends_the_question() {
    let mut harness = asking();
    harness
        .get_by_role_and_label(Role::Button, "Remove all")
        .click();
    harness.run();

    assert_eq!(harness.state().answer, Asked::Confirmed);
}

#[test]
fn cancel_ends_the_question_without_confirming() {
    let mut harness = asking();
    harness.get_by_role_and_label(Role::Button, "Keep").click();
    harness.run();

    assert_eq!(harness.state().answer, Asked::Dismissed);
}

#[test]
fn escape_ends_the_question_without_confirming() {
    let mut harness = asking();
    harness.key_press(Key::Escape);
    harness.run();

    assert!(!harness.state().open);
    assert_eq!(harness.state().answer, Asked::Dismissed);
}

#[test]
fn an_unanswered_question_stays() {
    let mut harness = asking();

    harness.run();

    assert!(harness.state().open);
}

/// egui leaves a disabled button out of the Tab order, so its reason is
/// in its description, where a screen reader finds it.
#[test]
fn a_waiting_answer_says_why_to_screen_readers() {
    let mut harness = harness(800.0, 200.0).build_ui(|ui| {
        _ = confirm_buttons_why(
            ui,
            "Cancel",
            "Add",
            ButtonKind::Primary,
            Some("Type a name first."),
        );
    });

    harness.run();
    let answer = harness.get_by_role_and_label(Role::Button, "Add");
    assert!(answer.accesskit_node().is_disabled());
    assert_eq!(
        answer.accesskit_node().description().as_deref(),
        Some("Type a name first.")
    );
}

#[test]
fn a_body_longer_than_the_window_leaves_the_answers_in_it() {
    let mut harness = harness(300.0, 200.0).build_ui(|ui| {
        let body = "Every queued change is lost. ".repeat(20);
        let texts = Question::danger("Remove all changes", "Close", &body, "Keep", "Remove all");
        question(ui.ctx(), Id::unique("question"), texts);
    });

    harness.run();
    let window = harness.ctx.content_rect();
    for name in ["Keep", "Remove all"] {
        let answer = harness.get_by_role_and_label(Role::Button, name).rect();
        assert!(window.contains_rect(answer), "{name}: {answer:?}");
    }
}

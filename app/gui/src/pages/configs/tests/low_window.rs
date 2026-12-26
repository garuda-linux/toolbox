//! The dialogs in the smallest window, in German and with a larger font.

use egui::accesskit::Role;
use egui::{Key, pos2};
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::configs::session::{Problem, ProblemCode, Session};
use toolbox_core::features::configs::viewing::{Viewed, Viewing};
use toolbox_gui_kit::testing::wheel_at;

use super::dialogs::{long_review, numbered};
use super::{Shown, edited, listed, page, path};
use crate::testing::small_window::{assert_answers_in_sight, show_smallest_german, shows_above};

const WORDS: &str = "ist ein symbolischer Link";
const FIRST: &str = "-line 0";
const LAST: &str = "+new line 299";

/// The review of a linked file with everything it can say above the diff.
fn review(times: f32) -> Shown {
    let Session::Review(mut changed, _) = long_review() else {
        panic!("no review");
    };

    changed.edit.target = edited("/etc/environment");
    let problem = Problem::new(ProblemCode::HelperEnded, "Input/output error");
    let session = Session::Review(changed, Some(problem));
    let mut harness = page(listed().with(session, Viewing::default()));
    show_smallest_german(&mut harness, times);
    harness
}

fn view(times: f32) -> Shown {
    let mut viewing = Viewing::default();
    let number = viewing.start(path("/etc/sudoers")).unwrap();
    let read = Viewed {
        path: path("/etc/sudoers.d/custom"),
        content: toolbox_text::OutsideText::keep_lines(&numbered("", 300)),
    };

    viewing.read(number, Ok(read));
    let mut harness = page(listed().with(Session::default(), viewing));
    show_smallest_german(&mut harness, times);
    harness
}

#[test]
fn the_answers_stay_in_the_smallest_window() {
    for times in [1.0, 1.5, 2.0] {
        let answers = [
            "configs-save",
            "configs-compare-again",
            "configs-discard-ask",
            "common-cancel",
        ];

        assert_answers_in_sight(&review(times), &answers);
        assert_answers_in_sight(&view(times), &["configs-copy-all", "configs-close"]);
    }
}

fn in_sight(harness: &Shown, label: &str) -> bool {
    shows_above(harness, "configs-save", label)
}

/// The words scroll away before the diff moves, and come back after it.
#[test]
fn the_keys_reach_both_ends_of_the_words_and_the_diff() {
    for times in [1.5, 2.0] {
        let mut harness = review(times);
        assert!(in_sight(&harness, WORDS) && !in_sight(&harness, FIRST));

        for (key, shown) in [
            (Key::End, FIRST),
            (Key::End, LAST),
            (Key::Home, FIRST),
            (Key::Home, WORDS),
        ] {
            harness.key_press(key);
            harness.run();

            assert!(
                in_sight(&harness, shown),
                "font times {times}: {key:?} does not show {shown}"
            );
        }

        harness.key_press(Key::PageDown);
        harness.run();
        assert!(!in_sight(&harness, WORDS));
    }
}

#[test]
fn the_wheel_reaches_both_ends_of_the_words_and_the_diff() {
    let mut harness = review(1.5);
    let body = pos2(300.0, 300.0);

    for (turn, shown) in [(-900.0, LAST), (900.0, WORDS)] {
        for _ in 0..30_u8 {
            wheel_at(&mut harness, body, turn);
        }

        assert!(in_sight(&harness, shown), "{shown} is out of sight");
    }
}

/// The window shows two of the five rows the diff keeps at least.
#[test]
fn page_down_skips_no_row_of_a_diff_the_window_cuts() {
    let mut harness = review(2.5);
    harness.key_press(Key::End);
    harness.run();
    assert!(in_sight(&harness, "-line 3") && !in_sight(&harness, "-line 4"));

    harness.key_press(Key::PageDown);
    harness.run();
    assert!(in_sight(&harness, "-line 4"));
}

#[test]
fn the_page_keys_reach_both_ends_of_a_shown_file() {
    for times in [1.0, 1.5, 2.0] {
        let mut harness = view(times);
        let start = shown_text(&harness).top();

        press_twice(&mut harness, Key::End);
        let close = crate::i18n::text(&harness.ctx, "configs-close");
        let answers = harness.get_all_by_label(&close).last().unwrap().rect();
        let end = shown_text(&harness).bottom();
        assert!(end <= answers.top(), "font times {times}: {end}");

        press_twice(&mut harness, Key::Home);
        let top = shown_text(&harness).top();
        assert!((top - start).abs() < 1.0, "font times {times}: {top}");
    }
}

fn shown_text(harness: &Shown) -> egui::Rect {
    harness.get_by_role(Role::MultilineTextInput).rect()
}

/// The words above the text scroll before it does.
fn press_twice(harness: &mut Shown, key: Key) {
    for _ in 0..2_u8 {
        harness.key_press(key);
        harness.run();
    }
}

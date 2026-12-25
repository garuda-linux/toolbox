use egui::{Id, ViewportCommand, ViewportEvent, ViewportId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::{finished, started};
use crate::app::{App, Setup};
use crate::testing::small_window::{assert_answers_in_sight, show_smallest_german};

const QUESTION: &str = "Quit While Changes Are Being Applied?";

fn running() -> Harness<'static, App> {
    let mut harness = Harness::builder().build_eframe(|cc| App::new(cc, Setup::default()));
    harness.run();
    harness.state_mut().console.take(started());
    harness.run();
    harness
}

pub(super) fn ask_to_close(harness: &mut Harness<'static, App>) {
    harness
        .input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .events
        .push(ViewportEvent::Close);
    harness.run_steps(10);
}

fn closes(harness: &Harness<'static, App>) -> bool {
    harness.output().viewport_output[&ViewportId::ROOT]
        .commands
        .contains(&ViewportCommand::Close)
}

/// The reason to ask went away with the run, and nobody said quit.
#[test]
fn a_run_that_ends_under_an_open_quit_question_keeps_the_window() {
    let mut harness = running();
    ask_to_close(&mut harness);
    assert!(harness.query_all_by_label(QUESTION).next().is_some());

    harness.state_mut().console.take(finished(true));
    harness.step();
    assert!(!closes(&harness));
    harness.run();

    assert!(!closes(&harness));
    assert!(harness.query_all_by_label(QUESTION).next().is_none());
}

/// micro quits on Ctrl+Q, the window stays.
#[test]
fn ctrl_q_in_the_console_terminal_goes_to_the_program_only() {
    let mut harness = running();
    harness.state_mut().state.console_open = true;
    harness.run();
    harness.get_by_label("Console output").click();
    harness.run();

    harness.event(egui::Event::Key {
        key: egui::Key::Q,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    });
    harness.step();

    assert!(!closes(&harness));
}

#[test]
fn the_smallest_window_shows_the_answers_to_the_quit_question() {
    let mut width = None;
    for times in [1.0, 1.5, 2.0] {
        let mut harness = running();
        show_smallest_german(&mut harness, times);
        ask_to_close(&mut harness);

        assert_answers_in_sight(&harness, &["close-running-quit", "close-running-keep"]);
        let dialog = Id::unique("toolbox_gui::app::closing");
        let area = harness.ctx.memory(|memory| memory.area_rect(dialog));
        let now = area.unwrap().width();
        let first = *width.get_or_insert(now);
        assert!((now - first).abs() < 1.0, "font times {times}: {now} wide");

        harness.set_size(vec2(480.0, 480.0));
        harness.run();
        assert_answers_in_sight(&harness, &["close-running-quit", "close-running-keep"]);
    }
}

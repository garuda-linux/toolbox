use egui::{ViewportCommand, ViewportEvent, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::{finished, started};
use crate::app::{App, Setup};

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

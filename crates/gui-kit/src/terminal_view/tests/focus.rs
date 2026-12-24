//! How the focus gets into a terminal that runs a program, and out again.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_terminal::{Terminal, TerminalSize};

use super::super::TerminalView;
use crate::testing::{click_at, harness};

/// Ctrl as Linux reports it, which `Modifiers::COMMAND` alone is not.
const CTRL: Modifiers = Modifiers {
    ctrl: true,
    ..Modifiers::COMMAND
};

struct Window {
    terminal: Terminal,
    bytes: Vec<u8>,
}

/// `Before` and `After` stand beside the terminal in the Tab order.
fn window() -> Harness<'static, Window> {
    let window = Window {
        terminal: Terminal::new(TerminalSize {
            columns: 40,
            rows: 6,
        }),
        bytes: Vec::new(),
    };

    let mut harness = harness(500.0, 200.0).with_step_dt(0.01).build_ui_state(
        |ui, window: &mut Window| {
            _ = ui.button("Before");
            let size = ui.available_size() - egui::vec2(0.0, 40.0);
            ui.allocate_ui(size, |ui| {
                let output = TerminalView::new(&mut window.terminal, "Console").show(ui);
                window.bytes.extend(output.bytes);
            });

            _ = ui.button("After");
        },
        window,
    );

    harness.step();
    harness
}

fn clicked_into() -> Harness<'static, Window> {
    let mut harness = window();
    let center = harness
        .get_by_role_and_label(Role::Terminal, "Console")
        .rect()
        .center();

    click_at(&mut harness, center);
    assert!(focused(&harness));
    harness
}

fn focused<S>(harness: &Harness<'_, S>) -> bool {
    harness
        .get_by_role_and_label(Role::Terminal, "Console")
        .is_focused()
}

#[test]
fn the_second_click_of_a_double_click_on_apply_leaves_the_terminal_alone() {
    let terminal = Terminal::new(TerminalSize {
        columns: 40,
        rows: 6,
    });

    let mut harness = harness(500.0, 200.0).with_step_dt(0.01).build_ui_state(
        |ui, (terminal, open): &mut (Terminal, bool)| {
            if *open {
                TerminalView::new(terminal, "Console").show(ui);
            } else {
                *open = ui
                    .add_sized(ui.available_size(), egui::Button::new("Apply"))
                    .clicked();
            }
        },
        (terminal, false),
    );

    harness.step();
    let center = harness.get_by_label("Apply").rect().center();
    click_at(&mut harness, center);
    click_at(&mut harness, center);
    assert!(!focused(&harness), "the click was meant for Apply");

    harness.run_steps(60);
    click_at(&mut harness, center);
    assert!(focused(&harness), "a click of its own");
}

#[test]
fn ctrl_tab_moves_the_focus_on_and_the_next_keys_with_it() {
    for (modifiers, next) in [(CTRL, "After"), (CTRL | Modifiers::SHIFT, "Before")] {
        let mut harness = clicked_into();

        harness.key_press_modifiers(modifiers, Key::Tab);
        harness.run();
        harness.event(Event::Text("x".to_owned()));
        harness.run();

        assert!(harness.get_by_label(next).is_focused(), "{next}");
        assert_eq!(harness.state().bytes, b"", "{next}");
    }
}

#[test]
fn what_was_typed_before_ctrl_tab_in_the_same_frame_still_arrives() {
    let mut harness = clicked_into();

    harness.input_mut().events.extend([
        Event::Text("y".to_owned()),
        Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: CTRL,
        },
        Event::Text("n".to_owned()),
    ]);
    harness.step();

    assert_eq!(harness.state().bytes, b"y");
}

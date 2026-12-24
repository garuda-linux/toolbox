//! A terminal without a program leaves the keyboard to the app.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_terminal::{Terminal, TerminalSize};

use super::super::{TerminalView, owns_keys};
use crate::testing::harness;

/// A button, the terminal of no program, and a button.
fn between_buttons(text: &'static [u8]) -> Harness<'static, Terminal> {
    let mut terminal = Terminal::new(TerminalSize {
        columns: 40,
        rows: 4,
    });

    terminal.feed(text);
    let mut harness = harness(400.0, 200.0).build_ui_state(
        move |ui, terminal: &mut Terminal| {
            _ = ui.button("before");
            ui.allocate_ui(vec2(380.0, 100.0), |ui| {
                TerminalView::new(terminal, "Console")
                    .running(false)
                    .empty(text.is_empty())
                    .show(ui);
            });
            _ = ui.button("after");
        },
        terminal,
    );

    harness.run();
    harness
}

fn drag(harness: &mut Harness<'_, Terminal>) {
    let rect = harness
        .get_by_role_and_label(Role::Terminal, "Console")
        .rect();

    let from = rect.left_top() + vec2(2.0, 4.0);
    let button = |pos: Pos2, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };

    harness.event(Event::PointerMoved(from));
    harness.event(button(from, true));
    harness.event(Event::PointerMoved(from + vec2(60.0, 0.0)));
    harness.event(button(from + vec2(60.0, 0.0), false));
    harness.run();
}

fn copies(harness: &mut Harness<'_, Terminal>) -> bool {
    // The press alone, as the harness keeps the newest frame's output only.
    harness.event(Event::Key {
        key: Key::C,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL | Modifiers::SHIFT,
    });
    harness.step();

    harness
        .output()
        .platform_output
        .commands
        .iter()
        .any(|command| matches!(command, egui::OutputCommand::CopyText(text) if text.starts_with("Done")))
}

#[test]
fn an_empty_terminal_takes_neither_a_drag_nor_the_focus() {
    let mut harness = between_buttons(b"");
    drag(&mut harness);

    assert!(harness.ctx.memory(egui::Memory::focused).is_none());

    harness.get_by_label("before").focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();

    assert!(harness.get_by_label("after").is_focused());
}

#[test]
fn an_ended_output_is_selected_and_the_keys_stay_the_apps() {
    let mut harness = between_buttons(b"Done with it");
    drag(&mut harness);

    assert!(!owns_keys(&harness.ctx));
    assert!(copies(&mut harness));

    harness.key_press(Key::Tab);
    harness.run();

    assert!(harness.get_by_label("after").is_focused());
}

#[test]
fn an_ended_output_is_scrolled_with_the_keys() {
    let mut harness = between_buttons(b"1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n8\r\n9\r\n10");
    harness.get_by_label("before").focus();
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();

    for (key, lines_up) in [
        (Key::ArrowUp, 1),
        (Key::ArrowUp, 2),
        (Key::ArrowDown, 1),
        (Key::PageUp, 4),
        (Key::PageDown, 1),
        (Key::Home, 6),
        (Key::End, 0),
    ] {
        harness.key_press(key);
        harness.run();

        assert_eq!(harness.state().display_offset(), lines_up, "{key:?}");
    }

    assert!(
        harness
            .get_by_role_and_label(Role::Terminal, "Console")
            .is_focused()
    );

    harness.key_press(Key::Tab);
    harness.run();

    assert!(harness.get_by_label("after").is_focused());
}

#[test]
fn an_ended_output_that_fits_leaves_the_arrows_to_the_focus() {
    let mut harness = between_buttons(b"Done with it");
    drag(&mut harness);
    harness.key_press(Key::ArrowDown);
    harness.run();

    assert!(harness.get_by_label("after").is_focused());
}

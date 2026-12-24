//! A program that asked for the mouse hears nothing of a click on a dialog
//! above its terminal.

use egui::accesskit::Role;
use egui::{Id, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_terminal::{Terminal, TerminalSize};

use super::super::TerminalView;
use crate::testing::{click_at, harness};
use crate::widgets::Modal;

struct Window {
    terminal: Terminal,
    asking: bool,
    bytes: Vec<u8>,
}

/// The terminal of a program that asked for clicks, under a dialog.
fn under_a_dialog() -> Harness<'static, Window> {
    let mut terminal = Terminal::new(TerminalSize {
        columns: 80,
        rows: 20,
    });

    terminal.feed(b"\x1b[?1000h\x1b[?1006h");

    let mut harness = harness(700.0, 500.0).build_ui_state(
        |ui, window: &mut Window| {
            let output = TerminalView::new(&mut window.terminal, "Console").show(ui);
            window.bytes.extend(output.bytes);

            if window.asking {
                let shown = Modal::new(Id::unique("question"), "Quit?")
                    .show(ui.ctx(), |ui| ui.button("Keep Editing").clicked());

                window.asking = !shown.inner && !shown.closed;
            }
        },
        Window {
            terminal,
            asking: true,
            bytes: Vec::new(),
        },
    );

    harness.run();
    harness
}

fn assert_only_the_dialog_hears(at: impl FnOnce(&Harness<'static, Window>) -> Pos2) {
    let mut harness = under_a_dialog();
    let at = at(&harness);
    click_at(&mut harness, at);
    assert!(!harness.state().asking, "the dialog took the click");
    assert_eq!(harness.state().bytes, b"");

    click_at(&mut harness, at);
    assert!(!harness.state().bytes.is_empty(), "a click of its own");
}

#[test]
fn a_click_on_the_dialog_stays_with_it() {
    assert_only_the_dialog_hears(|harness| harness.get_by_label("Keep Editing").rect().center());
}

#[test]
fn a_click_beside_the_dialog_stays_with_it() {
    assert_only_the_dialog_hears(|harness| {
        let terminal = harness.get_by_role_and_label(Role::Terminal, "Console");
        terminal.rect().left_top() + vec2(20.0, 20.0)
    });
}

//! What the focused terminal keeps of the keys while a program runs in it.

use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui::Setup;

use super::PALETTE;
use crate::common::{focus_terminal, launch, launch_running, press_ctrl as press};

#[test]
fn the_console_header_names_how_to_leave_its_terminal() {
    let hint = "Ctrl+Tab leaves the terminal.";
    let mut idle = launch(Setup::default());
    press(&mut idle, Key::J);
    assert!(
        toolbox_gui_kit::testing::painted_text(&idle, hint).is_none(),
        "no program takes the keys yet"
    );

    let (mut harness, _reports) = launch_running();
    press(&mut harness, Key::J);
    assert!(
        toolbox_gui_kit::testing::painted_text(&harness, hint).is_none(),
        "the keys are the app's until the terminal has the focus"
    );

    harness
        .get_by_role_and_label(Role::Terminal, "Console output")
        .click();
    harness.run();

    assert!(toolbox_gui_kit::testing::painted_text(&harness, hint).is_some());
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Terminal, "Console output")
            .accesskit_node()
            .description()
            .as_deref(),
        Some(hint)
    );

    harness.key_press_modifiers(Modifiers::CTRL, Key::Tab);
    harness.run();
    assert!(toolbox_gui_kit::testing::painted_text(&harness, hint).is_none());
}

#[test]
fn ctrl_and_a_digit_opens_the_page_from_the_focused_terminal() {
    let (mut harness, _reports) = launch_running();
    focus_terminal(&mut harness);

    press(&mut harness, Key::Num4);

    assert_eq!(harness.query_all_by_label("Gaming").count(), 2);
}

#[test]
fn ctrl_tab_leaves_the_clicked_terminal_of_a_running_program() {
    for modifiers in [Modifiers::CTRL, Modifiers::CTRL | Modifiers::SHIFT] {
        let (mut harness, _reports) = launch_running();
        focus_terminal(&mut harness);

        harness.key_press_modifiers(modifiers, Key::Tab);
        harness.run();

        let focused = harness
            .get_by_role_and_label(Role::Terminal, "Console output")
            .is_focused();

        assert!(!focused, "{modifiers:?}");

        press(&mut harness, Key::K);
        let palette = harness.query_by_role_and_label(Role::Dialog, PALETTE);
        assert!(palette.is_some(), "{modifiers:?}");
    }
}

/// nano in the Console cuts a line with Ctrl+K and vim pages with Ctrl+B.
#[test]
fn app_shortcuts_leave_the_keys_to_the_focused_terminal() {
    let (mut harness, _reports) = launch_running();
    focus_terminal(&mut harness);

    press(&mut harness, Key::K);
    press(&mut harness, Key::B);

    assert!(harness.query_by_label(PALETTE).is_none());
    assert!(harness.query_by_label("Collapse sidebar").is_some());
}

#[cfg(debug_assertions)]
#[test]
fn a_focused_terminal_keeps_f12() {
    let (mut harness, _reports) = launch_running();
    focus_terminal(&mut harness);

    harness.key_press(Key::F12);
    harness.run();

    assert!(!toolbox_gui::debug_overlay::showing(&harness.ctx));
}

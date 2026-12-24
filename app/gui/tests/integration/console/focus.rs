//! Where the keyboard stays in the Console's header while its controls come
//! and go with the run.

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use tokio::runtime::Runtime;
use toolbox_gui::App;
use toolbox_gui_kit::widgets::keyboard_focus;

use super::settle::{Gate, wait_for};
use super::{JAVA, app, installing_app, succeeding_script};
use crate::common::press_ctrl;

/// A control of the Home page.
const TILE: &str = "Disk: Not known";

#[test]
fn a_focused_cancel_hands_the_keyboard_to_close_when_the_run_ends() {
    let gate = Gate::new();
    let (mut harness, _runtime) = app(gate.hold(&succeeding_script()), JAVA);

    harness.get_by_label("Apply").click();
    wait_for(&mut harness, "Stop");
    harness.get_by_label("Stop").focus();
    harness.run();
    assert!(harness.get_by_label("Stop").is_focused());

    gate.open();
    wait_for(&mut harness, "All changes applied");

    assert!(
        harness.get_by_label("Hide the Console").is_focused(),
        "the keyboard went elsewhere once Cancel was gone"
    );
    assert!(!harness.get_by_label("Console output actions").is_focused());
}

#[test]
fn close_keeps_the_focus_while_the_menu_appears_beside_it() {
    let gate = Gate::new();
    let (mut harness, _runtime) = app(gate.hold(&succeeding_script()), JAVA);

    harness.get_by_label("Apply").click();
    wait_for(&mut harness, "Hide the Console");
    harness.get_by_label("Hide the Console").focus();
    harness.run();

    gate.open();
    wait_for(&mut harness, "All changes applied");

    assert!(harness.get_by_label("Hide the Console").is_focused());
}

/// The control a key brought the focus to, as only that one shows it.
fn shown_focus(harness: &Harness<'static, App>, label: &str) -> bool {
    harness.get_by_label(label).is_focused() && keyboard_focus(&harness.ctx).is_some()
}

/// Ctrl+Enter on the focused tile ran the queue to its end.
fn ran_from_tile() -> (Harness<'static, App>, Runtime) {
    let (mut harness, runtime) = app(succeeding_script(), JAVA);
    harness.get_by_label(TILE).focus();
    harness.run();
    press_ctrl(&mut harness, Key::Enter);
    wait_for(&mut harness, "All changes applied");
    (harness, runtime)
}

#[test]
fn a_run_started_by_a_key_ends_with_the_focus_shown_on_close() {
    let (harness, _runtime) = ran_from_tile();

    assert!(shown_focus(&harness, "Hide the Console"));
}

#[test]
fn escape_gives_the_focus_back_to_where_the_run_was_started() {
    let (mut harness, _runtime) = ran_from_tile();

    harness.key_press(Key::Escape);
    harness.run();

    assert!(harness.query_by_label("Hide the Console").is_none());
    assert!(shown_focus(&harness, TILE));
}

/// The Apply that was pressed is gone with the queue.
#[test]
fn hiding_the_console_by_key_focuses_the_page_when_its_opener_is_gone() {
    let (mut harness, _runtime) = installing_app(succeeding_script(), JAVA);
    harness.get_by_label("Apply").focus();
    harness.run();
    harness.key_press(Key::Space);
    wait_for(&mut harness, "All changes applied");
    assert!(harness.get_by_label("Hide the Console").is_focused());

    harness.key_press(Key::Space);
    harness.run();

    assert!(shown_focus(&harness, "Updates: Not known"));
}

#[test]
fn hiding_the_console_by_pointer_moves_no_focus() {
    let (mut harness, _runtime) = app(succeeding_script(), JAVA);
    harness.get_by_label("Apply").click();
    wait_for(&mut harness, "All changes applied");

    harness.get_by_label("Hide the Console").click();
    harness.run();

    assert_eq!(harness.ctx.memory(egui::Memory::focused), None);
}

/// Apply opens the Console and gives the focus to Close, which a repeat of
/// the key would press.
#[test]
fn a_key_held_on_the_footers_apply_leaves_the_console_open_and_the_run_alone() {
    for key in [Key::Enter, Key::Space] {
        let gate = Gate::new();
        let (mut harness, _runtime) = app(gate.hold(&succeeding_script()), JAVA);
        harness.get_by_label("Apply").focus();
        harness.run();

        harness.key_down(key);
        harness.step();
        wait_for(&mut harness, "Stop");
        for _ in 0_u8..4 {
            harness.key_down(key);
            harness.step();
        }

        assert!(
            harness.get_by_label("Hide the Console").is_focused(),
            "{key:?}"
        );
        assert!(harness.query_by_label("Stop").is_some(), "{key:?}");

        harness.key_up(key);
        harness.key_press(key);
        harness.run();
        assert!(harness.query_by_label("Stop").is_none(), "{key:?}");
        gate.open();
    }
}

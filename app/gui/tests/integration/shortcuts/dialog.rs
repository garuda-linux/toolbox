//! Over an open dialog only Quit and the zoom work, so no key acts on what
//! lies under it. The palette also keeps its own shortcut.

use egui::accesskit::Role;
use egui::{Key, Modifiers, ViewportCommand, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use tokio::runtime::Runtime;
use toolbox_gui::App;

use super::PALETTE;
use crate::common::{press_ctrl as press, queued_shown};
use crate::console::{JAVA, app, succeeding_script};

const QUESTION: &str = "The queued change is dropped. Your system stays as it is.";

/// Home with a queue that would apply, and the question about clearing it.
fn asked() -> (Harness<'static, App>, Runtime) {
    let (mut harness, runtime) = app(succeeding_script(), JAVA);
    harness.get_by_label("Review").click();
    harness.run();
    harness.get_by_label("Clear Queue…").click();
    harness.run();
    assert!(question_open(&harness));
    (harness, runtime)
}

fn question_open(harness: &Harness<'static, App>) -> bool {
    harness.query_all_by_label(QUESTION).next().is_some()
}

fn palette_open(harness: &Harness<'static, App>) -> bool {
    harness
        .query_by_role_and_label(Role::TextInput, PALETTE)
        .is_some()
}

/// Home as it was, with the queue waiting.
fn nothing_happened(harness: &Harness<'static, App>) -> bool {
    harness
        .get_by_role_and_label(Role::Tab, "Home")
        .accesskit_node()
        .is_selected()
        == Some(true)
        && harness.query_by_label("Collapse sidebar").is_some()
        && harness.query_by_label("Console output").is_none()
        && harness
            .query_by_label("No changes are being applied")
            .is_none()
        && queued_shown(harness)
}

fn press_the_others(harness: &mut Harness<'static, App>) {
    for key in [Key::Enter, Key::J, Key::F, Key::B, Key::Num3] {
        press(harness, key);
    }

    harness.key_press(Key::F1);
    harness.run();
}

fn zooms(harness: &mut Harness<'static, App>) -> bool {
    let before = harness.ctx.zoom_factor();
    press(harness, Key::Plus);
    let larger = harness.ctx.zoom_factor();
    press(harness, Key::Num0);
    larger > before
}

#[test]
fn a_dialog_keeps_the_shortcuts_from_what_lies_under_it() {
    let (mut harness, _runtime) = asked();

    press_the_others(&mut harness);
    press(&mut harness, Key::K);

    assert!(question_open(&harness));
    assert!(!palette_open(&harness));
    assert!(nothing_happened(&harness));
}

#[test]
fn quit_and_the_zoom_work_over_a_dialog() {
    let (mut harness, _runtime) = asked();
    assert!(zooms(&mut harness));

    harness.input_mut().events.push(egui::Event::Key {
        key: Key::Q,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    harness.step();

    assert!(
        harness.output().viewport_output[&ViewportId::ROOT]
            .commands
            .contains(&ViewportCommand::Close)
    );
}

#[test]
fn the_palettes_shortcut_closes_it() {
    let (mut harness, _runtime) = app(succeeding_script(), JAVA);

    for open in [true, false, true] {
        press(&mut harness, Key::K);

        assert_eq!(palette_open(&harness), open);
    }
}

#[test]
fn the_palette_keeps_the_other_shortcuts_from_the_page() {
    let (mut harness, _runtime) = app(succeeding_script(), JAVA);
    press(&mut harness, Key::K);

    press_the_others(&mut harness);
    assert!(palette_open(&harness));
    assert!(zooms(&mut harness));

    harness.key_press(Key::Escape);
    harness.run();
    assert!(nothing_happened(&harness));
}

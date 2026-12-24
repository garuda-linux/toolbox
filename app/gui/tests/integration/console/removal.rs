//! Ctrl+Enter with a removal queued shows the list before it applies, as
//! the footer's Apply does.

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::ChangeSet;
use toolbox_core::domains::Packages;
use toolbox_core::testing::Queue as _;
use toolbox_gui::App;
use toolbox_gui_kit::widgets::keyboard_focus;
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;

use super::settle::Gate;
use super::{queued_app, silent_script, succeeding_script, wait_for};
use crate::common::press_where_it_lies;

fn removing() -> ChangeSet {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>("steam".parse().unwrap(), Toggle::Off, &Snapshot::default());
    changes
}

#[test]
fn ctrl_enter_with_a_removal_queued_shows_the_list_and_runs_nothing() {
    let (mut harness, _runtime) = queued_app(silent_script(), removing());

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    harness.run();

    assert!(harness.query_by_label("Queued Changes").is_some());
    assert!(harness.get_by_label("Apply the Change").is_focused());
    assert!(keyboard_focus(&harness.ctx).is_some(), "the focus shows");
    assert!(harness.query_by_label("Console output").is_none());
}

#[test]
fn escape_from_the_list_ctrl_enter_opened_gives_the_focus_back() {
    let (mut harness, _runtime) = queued_app(silent_script(), removing());
    harness.get_by_label("Disk: Not known").focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    harness.run();

    harness.key_press(Key::Escape);
    harness.run();

    assert!(harness.query_by_label("Queued Changes").is_none());
    assert!(harness.get_by_label("Disk: Not known").is_focused());
}

#[test]
fn ctrl_enter_with_the_list_open_applies_the_removal() {
    let (mut harness, _runtime) = queued_app(silent_script(), removing());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    harness.run();

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    harness.step();

    wait_for(&mut harness, "All changes applied");
}

/// The repeats of a held key: more presses with no release between them.
fn hold(harness: &mut Harness<'static, App>, modifiers: Modifiers, key: Key) {
    for _ in 0_u8..3 {
        harness.key_down_modifiers(modifiers, key);
        harness.run();
    }
}

fn shows_the_list_and_runs_nothing(harness: &Harness<'static, App>) -> bool {
    harness.query_by_label("Queued Changes").is_some()
        && harness.query_by_label("Console output").is_none()
}

#[test]
fn a_held_ctrl_enter_shows_the_removal_and_runs_nothing() {
    let (mut harness, _runtime) = queued_app(silent_script(), removing());

    hold(&mut harness, Modifiers::COMMAND, Key::Enter);
    assert!(shows_the_list_and_runs_nothing(&harness));

    // Ctrl goes up first, and the list's Apply has the focus.
    hold(&mut harness, Modifiers::NONE, Key::Enter);
    assert!(shows_the_list_and_runs_nothing(&harness), "without Ctrl");
}

#[test]
fn a_key_held_on_the_footers_apply_shows_the_removal_and_runs_nothing() {
    for key in [Key::Enter, Key::Space] {
        let (mut harness, _runtime) = queued_app(silent_script(), removing());
        harness.get_by_label("Apply").focus();
        harness.run();

        hold(&mut harness, Modifiers::NONE, key);
        assert!(shows_the_list_and_runs_nothing(&harness), "{key:?}");

        harness.key_up(key);
        harness.key_press(key);
        harness.step();
        wait_for(&mut harness, "All changes applied");
    }
}

/// Apply comes in where Stop was once the run ends. With a removal queued
/// its click would open the list.
#[test]
fn a_second_click_meant_for_stop_does_not_reach_apply() {
    let gate = Gate::new();
    let (mut harness, _runtime) = queued_app(gate.hold(&succeeding_script()), removing());
    for _ in 0_u8..2 {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
        harness.step();
    }

    wait_for(&mut harness, "Stop");
    let stop = harness.get_by_label("Stop").rect().center();
    harness.hover_at(stop);
    harness.step();
    press_where_it_lies(&mut harness, stop);
    assert!(harness.query_by_label("Stopping…").is_some());

    gate.open();
    wait_for(&mut harness, "All changes applied");
    let apply = harness.get_by_label("Apply").rect();
    assert!(apply.contains(stop), "Apply is at {apply:?}, not {stop:?}");

    press_where_it_lies(&mut harness, stop);
    assert!(harness.query_by_label("Queued Changes").is_none());
}

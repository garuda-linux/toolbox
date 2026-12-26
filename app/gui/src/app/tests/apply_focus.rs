//! Ctrl+Enter with a removal queued opens the list with the keyboard on
//! its Apply, also where Apply still waits for a read.

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use tokio::runtime::Runtime;
use toolbox_services::testing::until;

use super::launch;
use super::orders::plan_sent;
use super::settle::{cowsay, gated, land_first_read, removing_cowsay, system};
use crate::app::{App, Setup, SystemPorts};
use crate::apply::ApplyHandle;
use crate::queue::Queue;
use crate::waking::Wake;

const APPLY: &str = "Apply the Change";

/// The list is open and Apply waits for the first read, which the returned
/// sender lands.
fn waiting(runtime: &Runtime) -> (Harness<'static, App>, std::sync::mpsc::Sender<()>) {
    let (release, snapshot) = gated(runtime, || system(&[cowsay()]));
    let (_reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        queue: Queue::in_memory(removing_cowsay()),
        apply: Some(apply),
        system: SystemPorts {
            snapshot: Some(snapshot),
            ..SystemPorts::default()
        },
        ..Setup::default()
    });

    harness.step();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    harness.run_steps(8);
    assert!(harness.state().first_read());
    assert!(harness.get_by_label(APPLY).accesskit_node().is_disabled());

    (harness, release)
}

#[test]
fn apply_takes_the_keyboard_once_the_first_read_lets_it() {
    let runtime = Runtime::new().unwrap();
    let (mut harness, release) = waiting(&runtime);

    land_first_read(&mut harness, &release);
    harness.run_steps(8);
    assert!(harness.get_by_label(APPLY).is_focused());

    harness.key_press(Key::Enter);
    until("Enter never applied", || {
        harness.step();
        plan_sent(&harness)
    });
}

/// Who moved on while Apply waited keeps the place they moved to.
#[test]
fn a_focus_moved_while_apply_waits_stays_where_it_is() {
    let runtime = Runtime::new().unwrap();
    let (mut harness, release) = waiting(&runtime);
    harness.key_press(Key::Tab);
    harness.run_steps(4);
    let moved = harness.ctx.memory(egui::Memory::focused);
    assert!(moved.is_some(), "Tab found nothing to focus");

    land_first_read(&mut harness, &release);
    harness.run_steps(8);
    assert_eq!(harness.ctx.memory(egui::Memory::focused), moved);
}

/// A list closed before Apply was free leaves nothing for the next one.
#[test]
fn a_list_closed_while_apply_waits_leaves_no_focus_behind() {
    let runtime = Runtime::new().unwrap();
    let (mut harness, release) = waiting(&runtime);
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    assert!(harness.query_by_label("Queued Changes").is_none());

    land_first_read(&mut harness, &release);
    harness.get_by_label("Review").click();
    harness.run_steps(8);
    assert!(!harness.get_by_label(APPLY).is_focused());
}

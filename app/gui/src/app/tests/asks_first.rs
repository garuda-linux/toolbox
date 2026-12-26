//! Apply asks once more about what the queue would stop of the session.

use std::sync::Arc;

use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable as _;
use egui_kittest::{Harness, Node};
use tempfile::TempDir;
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_core::domains::{SystemUnitMasks, SystemUnits};
use toolbox_core::testing::Queue as _;
use toolbox_instance::bus::queue::{Ask, Desk as _};
use toolbox_plan::Toggle;
use toolbox_services::testing::until;
use toolbox_state::Snapshot;
use toolbox_state::parts::{ListedUnits, SystemMaskLimits};
use toolbox_state::probes::FailedProbes;

use super::launch;
use super::orders::{click_apply, plan_sent};
use super::outside_edit::{adding_cowsay, kept_queue, queue_cowsay};
use super::settle::{gated, land_first_read, system};
use crate::app::{App, SessionPorts, Setup, SystemPorts};
use crate::instance::Arrivals;
use crate::queue::Queue;

const TITLE: &str = "Change What Your Session Needs?";

fn masking(unit: &str) -> ChangeSet {
    let mut changes = ChangeSet::default();
    changes.want::<SystemUnitMasks>(unit.parse().unwrap(), Toggle::On, &Snapshot::default());
    changes
}

fn switching_off(unit: &str) -> ChangeSet {
    let mut changes = ChangeSet::default();
    changes.want::<SystemUnits>(unit.parse().unwrap(), Toggle::Off, &Snapshot::default());
    changes
}

/// What the guards of the packages and the services check against.
fn machine() -> Snapshot {
    let mut snapshot = system(&[]);
    let units = ["sddm.service", "systemd-logind.service"];

    snapshot.insert(FailedProbes::default());
    snapshot.insert(SystemMaskLimits::default());
    snapshot.insert(ListedUnits(units.map(|unit| unit.parse().unwrap()).into()));
    snapshot
}

fn app_with(changes: ChangeSet) -> Harness<'static, App> {
    launch(Setup {
        queue: Queue::in_memory(changes),
        ..Setup::default()
    })
}

fn asked(harness: &Harness<'static, App>) -> bool {
    harness.query_all_by_label(TITLE).next().is_some()
}

/// The dialog's Apply, painted after the footer's.
fn yes<'a>(harness: &'a Harness<'static, App>) -> Node<'a> {
    harness.query_all_by_label("Apply").last().unwrap()
}

/// A queue with a mask opens its list first, and Apply from there goes on.
fn apply_from_the_list(harness: &mut Harness<'static, App>) {
    click_apply(harness);
    harness.run_steps(10);
    click_apply(harness);
}

/// The window restores `forged` from its file and reads the system.
fn window_of_a_file(forged: ChangeSet) -> (Harness<'static, App>, (TempDir, Runtime)) {
    let (queue, _path, alive) = kept_queue(forged);
    let (release, snapshot) = gated(&alive.1, machine);
    let mut harness = launch(Setup {
        queue,
        system: SystemPorts {
            snapshot: Some(snapshot),
            ..SystemPorts::default()
        },
        ..Setup::default()
    });

    land_first_read(&mut harness, &release);
    (harness, alive)
}

#[test]
fn a_forged_file_never_stops_the_session_unasked() {
    for forged in [
        masking("systemd-logind.service"),
        switching_off("sddm.service"),
    ] {
        let (mut harness, _alive) = window_of_a_file(forged);
        assert_eq!(harness.state().queue.changes().len(), 1);

        apply_from_the_list(&mut harness);
        until("Apply neither asked nor ran", || {
            harness.step();
            asked(&harness) || plan_sent(&harness)
        });

        assert!(asked(&harness));
        assert!(!plan_sent(&harness));

        yes(&harness).click();
        until("the plan was never sent", || {
            harness.step();
            plan_sent(&harness)
        });
    }
}

#[test]
fn a_no_keeps_the_queue_and_runs_nothing() {
    let mut harness = app_with(masking("NetworkManager.service"));

    apply_from_the_list(&mut harness);
    harness.run();
    assert!(asked(&harness));

    harness.key_press(Key::Escape);
    harness.run();

    assert!(!asked(&harness));
    assert!(!plan_sent(&harness));
    assert_eq!(harness.state().queue.changes().len(), 1);
}

/// Enter answers Cancel, so the key that applied never says yes too.
#[test]
fn the_keyboard_alone_answers() {
    let mut harness = app_with(masking("NetworkManager.service"));

    for _ in 0..2_u8 {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
        harness.run();
    }

    assert!(asked(&harness));
    harness.key_press(Key::Enter);
    harness.run();
    assert!(!asked(&harness));
    assert!(!plan_sent(&harness));

    apply_from_the_list(&mut harness);
    harness.run();
    for _ in 0..8_u8 {
        if yes(&harness).is_focused() {
            break;
        }

        harness.key_press(Key::Tab);
        harness.run();
    }

    harness.key_press(Key::Space);
    harness.step();
    assert!(plan_sent(&harness));
}

/// The Console's header holds the queue's buttons while it is open. An Apply
/// there would count as a click beside the open list, which drops an Apply that
/// waits, so only the list carries one then.
#[test]
fn an_apply_over_the_open_console_asks() {
    for queue in [
        masking("NetworkManager.service"),
        switching_off("sddm.service"),
    ] {
        let mut harness = app_with(queue);
        harness.state_mut().state.console_open = true;
        harness.run();
        harness.get_by_label("Review").click();
        harness.run();

        assert!(harness.query_by_label("Apply").is_none());
        harness.get_by_label("Apply the Change").click();
        harness.run();

        assert!(asked(&harness));
    }
}

/// What was asked about is no longer the queue.
#[test]
fn an_edit_from_outside_ends_the_question() {
    let mut harness = app_with(masking("NetworkManager.service"));
    apply_from_the_list(&mut harness);
    harness.run();

    queue_cowsay(&mut harness.state_mut().queue);
    harness.run();

    assert!(!asked(&harness));
    assert!(!plan_sent(&harness));
}

/// The writer has the file when the answer comes, so the plan waits a
/// frame or two with the answer it got.
#[test]
fn an_answer_holds_while_the_file_is_written() {
    let (mut harness, _alive) = window_of_a_file(masking("systemd-logind.service"));
    apply_from_the_list(&mut harness);
    until("Apply never asked", || {
        harness.step();
        asked(&harness)
    });

    let writing = harness.state().queue.writing().unwrap();
    let task = writing.hold();
    yes(&harness).click();
    harness.run_steps(3);
    assert!(!plan_sent(&harness));

    drop(task);
    until("the plan was never sent", || {
        harness.step();
        plan_sent(&harness)
    });
    assert!(!asked(&harness));
}

/// `queue add` in a terminal makes every guard check the queue again.
#[test]
fn a_mask_confirmed_on_the_page_outlasts_an_edit_from_outside() {
    let runtime = Runtime::new().unwrap();
    let (release, snapshot) = gated(&runtime, machine);
    let arrivals = Arc::new(Arrivals::new(crate::command::channel().0));
    let mut harness = launch(Setup {
        queue: Queue::in_memory(masking("systemd-logind.service")),
        system: SystemPorts {
            snapshot: Some(snapshot),
            ..SystemPorts::default()
        },
        session: SessionPorts {
            arrivals: Some(Arc::clone(&arrivals)),
            ..SessionPorts::default()
        },
        ..Setup::default()
    });

    land_first_read(&mut harness, &release);
    let seen = Arc::clone(harness.state().reading.latest().unwrap());

    let (ask, _answered) = Ask::new(adding_cowsay());
    arrivals.ask(ask);
    harness.step();
    release.send(()).unwrap();
    until("the read never landed", || {
        harness.step();
        !Arc::ptr_eq(harness.state().reading.latest().unwrap(), &seen)
    });

    let left: Vec<String> = harness
        .state()
        .queue
        .views()
        .into_iter()
        .map(|view| view.key)
        .collect();

    assert_eq!(left.len(), 2, "{left:?}");
}

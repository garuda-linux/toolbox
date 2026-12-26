//! The end of a run shows with the queue the read after it settled, so
//! no stale count and no Apply sit where Stop was for the read's time.

use std::collections::BTreeSet;
use std::sync::{Arc, mpsc};

use egui_kittest::Harness;
use parking_lot::Mutex;
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_core::features::maintenance::{self, Task};
use toolbox_core::features::packages::queue::toggle;
use toolbox_core::features::services::Answer;
use toolbox_plan::protocol::{Event, Mode, Outcome};
use toolbox_plan::{EditCopy, Editor, PackageName, Plan, Toggle, UserAction};
use toolbox_services::testing::until;
use toolbox_state::Snapshot;
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::{finished, launch, package_step, started};
use crate::app::{App, Setup, SystemPorts};
use crate::apply::{ApplyHandle, PlanId, Report};
use crate::console::Status;
use crate::page_service::{Owner, Run};
use crate::queue::Queue;
use crate::snapshot::SnapshotHandle;
use crate::waking::Wake;

pub(super) fn cowsay() -> PackageName {
    PackageName::new("cowsay").unwrap()
}

pub(super) fn system(installed: &[PackageName]) -> Snapshot {
    let installed: BTreeSet<PackageName> = installed.iter().cloned().collect();
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(installed.clone()));
    snapshot.insert(SyncPackages(installed));
    snapshot.insert(PackageGraph::default());
    snapshot
}

/// One queued removal.
pub(super) fn removing_cowsay() -> ChangeSet {
    let mut changes = ChangeSet::default();
    toggle(&cowsay(), Toggle::Off, &system(&[cowsay()]), &mut changes).unwrap();
    changes
}

pub(super) fn edit_kdeglobals() -> Plan {
    Plan::user(UserAction::EditFile {
        editor: Editor::Micro,
        copy: EditCopy::new("/run/user/1000/garuda-toolbox/edit/7-a/kdeglobals").unwrap(),
    })
}

/// Reads of `probe`, each of which waits for the test to release it.
pub(super) fn gated(
    runtime: &Runtime,
    probe: impl Fn() -> Snapshot + Send + Sync + 'static,
) -> (mpsc::Sender<()>, SnapshotHandle) {
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let snapshot = crate::snapshot::spawn(runtime.handle(), Wake::none(), move || {
        gate.lock().recv().unwrap();
        (probe(), Vec::new())
    });

    (release, snapshot)
}

pub(super) fn land_first_read(harness: &mut Harness<'static, App>, release: &mpsc::Sender<()>) {
    release.send(()).unwrap();
    until("the first read never landed", || {
        harness.step();
        !harness.state().first_read()
    });
}

#[test]
fn a_run_ends_in_the_frame_its_read_settles_the_queue() {
    let runtime = Runtime::new().unwrap();
    let state = Arc::new(Mutex::new(system(&[cowsay()])));
    let probed = Arc::clone(&state);
    let (release, snapshot) = gated(&runtime, move || probed.lock().clone());
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        queue: Queue::in_memory(removing_cowsay()),
        apply: Some(apply),
        system: SystemPorts {
            snapshot: Some(snapshot),
            ..SystemPorts::default()
        },
        ..Setup::default()
    });

    land_first_read(&mut harness, &release);

    reports.send(started());
    harness.step();
    *state.lock() = system(&[]);
    reports.send(finished(true));
    for _ in 0..3_u8 {
        harness.step();
    }

    assert_eq!(harness.state().console.status(), Status::Running);
    assert_eq!(harness.state().queue.changes().len(), 1);

    release.send(()).unwrap();
    until("the run never ended", || {
        harness.step();
        harness.state().console.status() != Status::Running
    });

    assert!(harness.state().queue.changes().is_empty());
}

/// How many changes stay queued after the removal of orphans found none.
fn left_after_no_orphan(mode: Mode) -> usize {
    let mut changes = ChangeSet::default();
    maintenance::queue(
        Task::RemoveOrphans,
        Toggle::On,
        &mut changes,
        &Snapshot::default(),
    );

    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        queue: Queue::in_memory(changes),
        apply: Some(apply),
        mode,
        ..Setup::default()
    });

    let ctx = harness.ctx.clone();
    let app = harness.state_mut();
    let plan = app.queue.plan().unwrap().agreed(Answer::Missing).unwrap();
    let step = plan.steps()[0].id;
    let marked = app.queue.sent(&plan, mode);
    assert!(app.run_marked(&ctx, Run::in_console(plan, Owner::Queue), marked));

    reports.send(Report::PlanStarted {
        plan: PlanId::new(1),
        steps: vec![package_step(step)],
    });
    reports.send(Report::Step(Event::Started { step }));
    reports.send(Report::Step(Event::Finished {
        step,
        outcome: Outcome::Skipped,
    }));
    reports.send(finished(true));
    harness.run_steps(10);
    harness.state().queue.changes().len()
}

#[test]
fn a_one_off_that_found_nothing_to_do_leaves_the_queue() {
    assert_eq!(left_after_no_orphan(Mode::Run), 0);
    assert_eq!(left_after_no_orphan(Mode::DryRun), 1);
}

/// The review of an edit waits for no read, as the editor changed a copy.
#[test]
fn an_editor_ends_without_a_read() {
    let runtime = Runtime::new().unwrap();
    let (release, snapshot) = gated(&runtime, Snapshot::default);
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        apply: Some(apply),
        system: SystemPorts {
            snapshot: Some(snapshot),
            ..SystemPorts::default()
        },
        ..Setup::default()
    });

    land_first_read(&mut harness, &release);

    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .run_owned(&ctx, Run::in_console(edit_kdeglobals(), Owner::Configs));
    reports.send(started());
    reports.send(finished(true));
    for _ in 0..3_u8 {
        harness.step();
    }

    assert_eq!(harness.state().console.status(), Status::Succeeded);
    drop(release);
}

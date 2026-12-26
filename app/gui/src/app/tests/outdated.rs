//! A refusal goes when the queue no longer holds its reason.

use std::sync::Arc;

use egui_kittest::Harness;
use toolbox_core::ChangeSet;
use toolbox_core::features::boot::edit::{Edit, edit};
use toolbox_core::testing::features::kernels::{package, system};
use toolbox_plan::{GrubState, Toggle};
use toolbox_state::boot::CurrentGrub;
use toolbox_state::packages::PackageGraph;

use super::{App, Setup, launch, send};
use crate::app::StartState;
use crate::command::{AppCommand, Command, KernelCommand, KernelEdit, UiCommand};
use crate::page::PageId;
use crate::queue::Queue;

const LTS_ENTRY: &str = "gnulinux-advanced-ab12>gnulinux-linux-lts-advanced-ab12";

/// The Kernels page with the entry of `linux-lts` queued as the default,
/// after a click on Remove of `kernel`.
fn after_remove(kernel: &str) -> Harness<'static, App> {
    let mut snapshot = system();
    snapshot.insert(CurrentGrub(GrubState::read("GRUB_DEFAULT=0\n")));
    snapshot.insert(PackageGraph::default());

    let mut changes = ChangeSet::default();
    edit(Edit::Default(LTS_ENTRY.to_owned()), &mut changes, &snapshot).unwrap();

    let mut harness = launch(Setup {
        queue: Queue::in_memory(changes),
        start: StartState {
            open: Some(PageId::Kernels),
            ..StartState::default()
        },
        ..Setup::default()
    });

    harness.state_mut().seen = Arc::new(snapshot);
    send(
        &mut harness,
        AppCommand::Kernel(KernelCommand::Edit(KernelEdit::Toggle {
            kernel: package(kernel),
            on: Toggle::Off,
        })),
    );
    harness.run_steps(3);
    assert!(refused(&harness));
    harness
}

fn refused(harness: &Harness<'static, App>) -> bool {
    harness.state().services.kernels.refusal().is_some()
}

fn remove_all(harness: &mut Harness<'static, App>) {
    let ctx = harness.ctx.clone();
    let clear = Command::Confirmed(UiCommand::ClearChanges);
    harness.state_mut().run(&ctx, clear);
    harness.run_steps(3);
}

#[test]
fn a_refusal_goes_with_the_queued_change_behind_it() {
    let mut harness = after_remove("linux-lts");

    remove_all(&mut harness);
    assert_eq!(harness.state().services.kernels.refusal(), None);
    assert!(harness.state().queue.changes().is_empty());
}

#[test]
fn a_refusal_whose_reason_still_stands_stays_when_the_queue_empties() {
    let mut harness = after_remove("linux");

    remove_all(&mut harness);

    assert!(refused(&harness));
}

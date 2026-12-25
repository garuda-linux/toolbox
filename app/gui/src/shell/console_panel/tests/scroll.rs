use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::console::StepKind;
use toolbox_plan::StepId;
use toolbox_plan::protocol::{Failure, Mode};

/// The step list of a window 400 px tall.
const SHOWN: f32 = 160.0;

use super::super::list::steps;
use crate::console::{StepRow, StepState};

fn twelve_steps(state: impl Fn(u32) -> StepState) -> Vec<StepRow> {
    (1..=12)
        .map(|number| StepRow {
            id: StepId::new(number),
            command: format!("step {number}"),
            state: state(number),
            kind: StepKind::Plain,
        })
        .collect()
}

#[test]
fn the_step_list_in_the_sheet_scrolls_over_a_scrolling_page() {
    let rows = twelve_steps(|_| StepState::Waiting);

    let room = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0));
    let place = super::super::Place { room, out: 1.0 };
    let mut harness = toolbox_gui_kit::testing::harness(600.0, 400.0).build_ui(move |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            for line in 0..200_u32 {
                ui.label(format!("page {line}"));
            }
        });
        _ = super::super::sheet::show(ui.ctx(), place, "Resize", egui::Frame::new(), |ui| {
            steps(ui, &rows, Mode::Run);
        });
    });

    harness.run();

    let before = harness.get_by_label("step 1").rect();
    toolbox_gui_kit::testing::wheel_at(&mut harness, before.center(), -100.0);

    let after = harness.get_by_label("step 1").rect().top();
    assert!(
        after < before.top(),
        "step 1 stayed at {after} after a wheel turn over the list"
    );
}

/// A long plan runs its later steps below the list's fold, where the
/// running one would hide.
#[test]
fn the_running_step_scrolls_into_view() {
    let shown = |running: u32| {
        let rows = twelve_steps(|number| match number.cmp(&running) {
            core::cmp::Ordering::Less => StepState::Succeeded,
            core::cmp::Ordering::Equal => StepState::Running,
            core::cmp::Ordering::Greater => StepState::Waiting,
        });

        let mut harness = toolbox_gui_kit::testing::harness(600.0, 400.0)
            .build_ui(move |ui| steps(ui, &rows, Mode::Run));

        harness.run();
        harness
    };

    let first = shown(1).get_by_label("step 1").rect();
    let running = shown(11).get_by_label("step 11").rect();
    assert!(
        running.bottom() <= first.top() + SHOWN + 1.0,
        "the running step ends at {}, the list shows {} px from {}",
        running.bottom(),
        SHOWN,
        first.top()
    );
}

/// A run goes on after a step that failed, so that step may have
/// scrolled away.
#[test]
fn a_run_that_ended_shows_the_step_that_failed() {
    let state = std::rc::Rc::new(core::cell::Cell::new(StepState::Running));
    let last = std::rc::Rc::clone(&state);
    let mut harness = toolbox_gui_kit::testing::harness(600.0, 400.0).build_ui(move |ui| {
        let rows = twelve_steps(|number| match number {
            2 => StepState::Failed(Failure::Unknown),
            12 => last.get(),
            _ => StepState::Succeeded,
        });

        steps(ui, &rows, Mode::Run);
    });

    harness.run();
    let hidden = harness.get_by_label("step 2").rect();
    assert!(hidden.bottom() < 0.0, "nothing to bring back: {hidden:?}");

    state.set(StepState::Succeeded);
    harness.run();
    let shown = harness.get_by_label("step 2").rect();
    assert!(shown.top() > 0.0, "the failed step is at {shown:?}");
}

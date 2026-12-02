use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::console::StepKind;
use toolbox_plan::StepId;
use toolbox_plan::protocol::Mode;

use super::super::list::steps;
use crate::console::{StepRow, StepState};

#[test]
fn the_step_list_in_the_sheet_scrolls_over_a_scrolling_page() {
    let rows: Vec<StepRow> = (1..=12_u32)
        .map(|number| StepRow {
            id: StepId::new(number),
            command: format!("step {number}"),
            state: StepState::Waiting,
            kind: StepKind::Plain,
        })
        .collect();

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
        let rows: Vec<StepRow> = (1..=12_u32)
            .map(|number| StepRow {
                id: StepId::new(number),
                command: format!("step {number}"),
                state: match number.cmp(&running) {
                    core::cmp::Ordering::Less => StepState::Succeeded,
                    core::cmp::Ordering::Equal => StepState::Running,
                    core::cmp::Ordering::Greater => StepState::Waiting,
                },
                kind: StepKind::Plain,
            })
            .collect();

        let mut harness = toolbox_gui_kit::testing::harness(600.0, 400.0)
            .build_ui(move |ui| steps(ui, &rows, Mode::Run));

        harness.run();
        harness
    };

    let first = shown(1).get_by_label("step 1").rect();
    let running = shown(11).get_by_label("step 11").rect();
    assert!(
        running.bottom() <= first.top() + super::super::STEPS_HEIGHT + 1.0,
        "the running step ends at {}, the list shows {} px from {}",
        running.bottom(),
        super::super::STEPS_HEIGHT,
        first.top()
    );
}

use egui::accesskit::Role;
use egui::{Key, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_plan::StepId;
use toolbox_plan::protocol::Event;

use super::{start, terminal_box};
use crate::apply::Report;
use crate::console::Console;

/// Whether the line of a focused tile runs along the bottom of the box.
fn lined(harness: &Harness<'_, Console>) -> bool {
    let tokens = toolbox_gui_kit::tokens::current(&harness.ctx);
    let frame = toolbox_gui_kit::testing::filled_rect(harness, tokens.terminal).expect("the box");

    harness.output().shapes.iter().any(|clipped| {
        matches!(clipped.shape, Shape::LineSegment { points: [from, to], stroke }
            if stroke.color == tokens.accent_tint
                && from.y > frame.bottom() - 1.0
                && to.x - from.x > frame.width() / 2.0)
    })
}

#[test]
fn a_finished_output_a_key_reached_shows_the_focus() {
    let mut harness = terminal_box(false);
    start(&mut harness);
    let step = StepId::new(1);
    harness.state_mut().take(Report::Step(Event::Output {
        step,
        data: "done".to_owned(),
    }));
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();

    assert!(harness.get_by_role(Role::Terminal).is_focused());
    assert!(!lined(&harness));

    harness
        .state_mut()
        .take(Report::PlanFinished { succeeded: true });
    harness.run();

    assert!(harness.get_by_role(Role::Terminal).is_focused());
    assert!(lined(&harness));
}

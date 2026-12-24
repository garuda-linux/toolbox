use core::cell::RefCell;
use std::rc::Rc;

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Sense, pos2, vec2};

const GRIP: Pos2 = pos2(50.0, 10.0);
const BELOW: Pos2 = pos2(50.0, 150.0);

const fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Which of two areas dragged by the end of `frames`, each a frame's
/// events.
fn dragged(frames: &[&[Event]]) -> Vec<&'static str> {
    let ctx = egui::Context::default();
    super::install(&ctx);
    let started = Rc::new(RefCell::new(Vec::new()));

    for events in frames {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 200.0))),
            events: events.to_vec(),
            ..egui::RawInput::default()
        };

        let seen = Rc::clone(&started);
        ctx.run_ui(input, |ui| {
            for (name, top) in [("grip", 0.0), ("terminal", 100.0)] {
                let rect = Rect::from_min_size(pos2(0.0, top), vec2(100.0, 100.0));
                let area = ui.interact(rect, egui::Id::unique(name), Sense::click_and_drag());

                if area.drag_started() {
                    seen.borrow_mut().push(name);
                }
            }
        })
        .drop_without_applying_deltas();
    }

    started.take()
}

#[test]
fn a_press_and_its_drag_in_one_frame_belong_to_the_pressed_area() {
    let all = [
        Event::PointerMoved(GRIP),
        button(GRIP, true),
        Event::PointerMoved(BELOW),
    ];

    assert_eq!(dragged(&[&[], &all, &[], &[]]), ["grip"]);
}

#[test]
fn what_waits_for_the_next_frame_comes_before_its_own_events() {
    let first = [
        Event::PointerMoved(GRIP),
        button(GRIP, true),
        Event::PointerMoved(BELOW),
    ];

    let second = [
        button(BELOW, false),
        button(BELOW, true),
        Event::PointerMoved(GRIP),
    ];

    assert_eq!(
        dragged(&[&[], &first, &[], &second, &[], &[]]),
        ["grip", "terminal"]
    );
}

#[test]
fn a_drag_that_ends_in_the_frame_of_its_moves_still_drags() {
    let quick = [
        Event::PointerMoved(GRIP),
        button(GRIP, true),
        Event::PointerMoved(BELOW),
        button(BELOW, false),
    ];

    assert_eq!(dragged(&[&[], &quick, &[], &[], &[]]), ["grip"]);
}

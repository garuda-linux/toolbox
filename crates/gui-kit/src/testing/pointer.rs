//! Pointer input a test sends: clicks and the mouse wheel.

pub fn click_at<State>(harness: &mut egui_kittest::Harness<'_, State>, at: egui::Pos2) {
    harness.event(egui::Event::PointerMoved(at));
    harness.event(primary_button(at, true));
    harness.step();
    harness.event(primary_button(at, false));
    harness.run();
}

/// Turns the wheel at `at`. A negative `delta` scrolls the content up.
pub fn wheel_at<State>(harness: &mut egui_kittest::Harness<'_, State>, at: egui::Pos2, delta: f32) {
    harness.event(egui::Event::PointerMoved(at));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, delta),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    harness.run();
}

/// Turns the mouse wheel by `points` with the pointer at (200, 200) and
/// runs the harness until it settles.
pub fn scroll<State>(harness: &mut egui_kittest::Harness<'_, State>, points: f32) {
    harness.event(egui::Event::PointerMoved(egui::pos2(200.0, 200.0)));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -points),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    harness.run();
}

/// Both clicks of a double click in one frame, as a slow frame gets them.
pub fn double_click_at<State>(harness: &mut egui_kittest::Harness<'_, State>, at: egui::Pos2) {
    push_click(harness, at);
    push_click(harness, at);
    harness.run();
}

/// A whole click in the next frame, which the test runs.
pub fn push_click<State>(harness: &mut egui_kittest::Harness<'_, State>, at: egui::Pos2) {
    let events = &mut harness.input_mut().events;
    events.extend([true, false].map(|pressed| primary_button(at, pressed)));
}

const fn primary_button(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

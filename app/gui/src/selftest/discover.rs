use egui::Key;

use super::step::Step;

#[must_use = "the steps do nothing until a suite runs them"]
pub fn steps() -> Vec<Step> {
    let [field, firefox] = Step::type_into("Search apps", "firefox");
    let [field_again, nothing] = Step::type_into("Search apps", "-nothing");

    vec![
        Step::WaitGone("Reading the system…"),
        Step::shortcut(Key::Num5),
        Step::wait("Sort apps"),
        Step::Shot("discover"),
        field,
        firefox,
        // The self-test window is wide, so the details open beside the list
        // and no Back button shows.
        Step::click("Firefox"),
        Step::wait("Close the Details"),
        Step::Shot("discover-details"),
        Step::press(Key::Escape),
        Step::WaitGone("Close the Details"),
        Step::press(Key::Enter),
        Step::wait("Close the Details"),
        Step::button("Install Firefox"),
        Step::wait("Queued: install"),
        Step::Shot("discover-queued"),
        field_again,
        nothing,
        Step::WaitContaining("Nothing matches"),
        Step::Shot("discover-nothing"),
    ]
}

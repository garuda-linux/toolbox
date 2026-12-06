//! The Maintenance page: an operation queued and taken back, another applied
//! through the dry-run helper, then the reset and Repairs tabs. A run starts
//! no program and changes no file of the home: the reset looks at the
//! script's own folders. Earlier suites may leave changes queued, so the
//! waits look at this page's own buttons.

use egui::Key;

use super::step::Step;

const NOTHING: &str = "Nothing to reset: the settings are Garuda's defaults already.";

#[must_use = "the steps do nothing until a suite runs them"]
pub fn steps() -> Vec<Step> {
    vec![
        Step::WaitGone("Reading the system…"),
        Step::tab("Maintenance"),
        Step::wait("Package Care"),
        Step::Shot("maintenance"),
        // Each row's menu queues its task and offers Remove from Queue
        // while the task waits.
        Step::button("More actions for Remove orphans"),
        Step::click("Queue Removal"),
        Step::wait("Runs with Apply"),
        Step::Shot("maintenance-queued"),
        Step::button("More actions for Remove orphans"),
        Step::click("Remove from Queue"),
        Step::WaitGone("Runs with Apply"),
        Step::button("More actions for Clean package cache"),
        Step::click("Queue Cleanup"),
        Step::wait("Runs with Apply"),
        Step::click("Apply"),
        Step::wait("Test mode: nothing was changed"),
        // A test run skips every step, so the cleanup stays queued.
        Step::wait("Runs with Apply"),
        Step::Shot("maintenance-applied"),
        // A test run prints nothing, so the Console's menu offers only to
        // clear it. Sharing is covered by the integration tests.
        Step::click("Console output actions"),
        Step::wait("Clear Output"),
        Step::Shot("console-menu"),
        Step::click("Clear Output"),
        Step::WaitGone("Test mode: nothing was changed"),
        Step::wait("No changes are being applied"),
        Step::shortcut(Key::J),
        Step::WaitGone("No changes are being applied"),
        Step::radio("Reset Settings"),
        Step::wait("Application Settings"),
        Step::Shot("maintenance-reset"),
        // The script's own skel folder and home: Starship's settings equal
        // their default, Micro's are new. Cancel leaves the home as it is.
        Step::click_checkbox("Starship"),
        Step::button("Reset Selected…"),
        Step::wait(NOTHING),
        Step::Shot("maintenance-reset-nothing"),
        // The banner leaves and the rows move up before the next click.
        Step::click_checkbox("Starship"),
        Step::WaitGone(NOTHING),
        Step::click_checkbox("Micro"),
        Step::button("Reset Selected…"),
        Step::wait("~/.config/micro/settings.json  (new)"),
        Step::Shot("maintenance-reset-question"),
        Step::button("Cancel"),
        Step::WaitGone("~/.config/micro/settings.json  (new)"),
        // The palette opens the tab that holds a repair.
        Step::shortcut(Key::K),
        Step::Text("reset audio"),
        Step::WaitContaining("Reset audio Repairs"),
        Step::Shot("maintenance-palette"),
        Step::press(Key::Enter),
        Step::wait("Repairs"),
        Step::Shot("maintenance-repairs"),
    ]
}

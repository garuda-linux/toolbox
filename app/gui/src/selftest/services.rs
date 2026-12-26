//! Services on the real system: the system units, then the user's. Which
//! units a machine has is not known here, so the switches and the menu
//! are left to the kittest tests. Only the suite of the session's units
//! names one.

use egui::Key;

use super::step::Step;

const QUESTION: &str = "Change What Your Session Needs?";

#[must_use = "the steps do nothing until a suite runs them"]
pub fn steps() -> Vec<Step> {
    vec![
        Step::WaitGone("Reading the system…"),
        Step::shortcut(Key::Num7),
        Step::wait("Search services"),
        Step::WaitGone("Reading the services…"),
        Step::Shot("services"),
        Step::click("User"),
        Step::WaitGone("Reading the services…"),
        Step::Shot("services-user"),
    ]
}

/// The masked system units. The chips take clicks only once systemd
/// answered, so the suite needs a system bus.
#[must_use = "the steps do nothing until a suite runs them"]
pub fn systemd_steps() -> Vec<Step> {
    vec![
        Step::WaitGone("Reading the system…"),
        Step::shortcut(Key::Num7),
        Step::WaitGone("Reading the services…"),
        Step::button("Masked"),
        Step::Shot("services-masked"),
        Step::button("Inactive"),
        Step::Shot("services-dead"),
        Step::click("User"),
        Step::WaitGone("Reading the services…"),
        Step::Shot("services-user-dead"),
    ]
}

/// NetworkManager off at boot: the page asks before it queues the change, and
/// Apply asks once more. Its switch works on every distribution, while NixOS
/// keeps its own file where a mask would go.
#[must_use = "the steps do nothing until a suite runs them"]
pub fn session_steps() -> Vec<Step> {
    let [search, network_manager] = Step::type_into("Search services", "NetworkManager.service");

    vec![
        Step::WaitGone("Reading the system…"),
        Step::shortcut(Key::Num7),
        Step::WaitGone("Reading the services…"),
        Step::button("Enabled"),
        search,
        network_manager,
        Step::click_checkbox("Start NetworkManager.service at boot"),
        Step::wait("Disable NetworkManager.service?"),
        Step::button("Disable"),
        Step::WaitContaining("change queued"),
        Step::click("Review"),
        Step::click("Apply the Change"),
        Step::wait(QUESTION),
        Step::Shot("services-asks-at-apply"),
        Step::button("Cancel"),
        Step::WaitGone(QUESTION),
        // The list stays open below the question.
        Step::click("Apply the Change"),
        Step::wait(QUESTION),
        Step::button("Apply"),
        Step::wait("Test mode: nothing was changed"),
        Step::Shot("services-applied"),
    ]
}

use egui::Key;

use super::step::Step;

#[must_use = "the steps do nothing until a suite runs them"]
pub fn steps() -> Vec<Step> {
    let [search_field, no_match] = Step::type_into("Search this page", "zz-nothing-matches");
    let [docker_field, docker] = Step::type_into("Search this page", "docker");

    vec![
        Step::WaitGone("Reading the system…"),
        Step::shortcut(Key::Num3),
        Step::wait("Audio"),
        Step::Shot("components"),
        search_field,
        no_match,
        Step::wait("Nothing matches “zz-nothing-matches”"),
        Step::Shot("components-no-match"),
        Step::click("Clear Search"),
        Step::wait("Audio"),
        // A package of Arch's own repositories, so plain Arch offers it too.
        Step::button("Install EasyEffects"),
        Step::WaitContaining("change queued"),
        Step::click("Review"),
        Step::WaitContaining("easyeffects"),
        Step::Shot("components-queued"),
        Step::click("Apply the Change"),
        Step::wait("Test mode: nothing was changed"),
        Step::Shot("components-applied"),
        // The Console sheet covers the next suite's page.
        Step::click("Hide the Console"),
        Step::WaitGone("Test mode: nothing was changed"),
        // Docker Compose needs Docker, so both leave with one click.
        docker_field,
        docker,
        Step::button("Install Docker"),
        Step::button("Install Docker Compose"),
        Step::click("Review"),
        Step::click("Remove “Install docker”"),
        Step::wait("Taken back: Install docker, Install docker-compose"),
        Step::Shot("components-taken-back"),
        // The note waits for a focused window, which this one is not, and
        // would cover the next suites' shots.
        Step::click("Taken back: Install docker, Install docker-compose"),
        Step::press(Key::Escape),
        Step::click("Clear Search"),
    ]
}

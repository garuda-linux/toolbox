//! The Users and groups page on the real system: the accounts, the add
//! dialog refusing a bad name, and the groups. A dry run's helper cannot
//! read `/etc/shadow`, so the page says the lock state is not known.

use egui::Key;

use super::step::Step;

#[must_use = "the steps do nothing until a suite runs them"]
pub fn steps() -> Vec<Step> {
    let [field, bad_name] = Step::type_into("User name", "Bad Name");

    // A login typed by hand stays when the full name changes after it.
    let [full_name_field, full_name] = Step::type_into("Full name", "Grace Hopper");

    vec![
        Step::WaitGone("Reading the system…"),
        Step::tab("Users and Groups"),
        Step::WaitEither("Add User…", "User accounts are not available"),
        Step::WaitContaining("Showing"),
        Step::WaitGone("Checking which accounts are locked…"),
        Step::Shot("users"),
        Step::button("Add User…"),
        field,
        bad_name,
        Step::WaitContaining("Names start with a lowercase letter"),
        full_name_field,
        full_name,
        Step::WaitContaining("Names start with a lowercase letter"),
        Step::disabled_button("Add User Now"),
        Step::Shot("users-add"),
        Step::press(Key::Escape),
        Step::WaitGone("Add a User"),
        Step::radio("Groups"),
        Step::WaitContaining("Group ID"),
        Step::Shot("users-groups"),
    ]
}

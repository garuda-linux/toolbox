use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::ChangeSet;
use toolbox_core::domains::RemovedUsers;
use toolbox_core::testing::Queue as _;
use toolbox_plan::{HomeFolder, MAX_PASSWORD_BYTES};

use super::dialogs::type_into;
use super::{from_menu, name, page, page_with_queue, system, unlocked};

#[test]
fn a_pasted_password_past_the_limit_says_it_was_cut() {
    let mut harness = from_menu("ada", "Set Password…");

    let long = "x".repeat(MAX_PASSWORD_BYTES + 40);
    type_into(&mut harness, Role::PasswordInput, "Password", &long);

    assert!(
        harness
            .query_by_label("The password is too long.")
            .is_some()
    );
}

#[test]
fn a_password_of_only_blanks_says_so() {
    let mut harness = from_menu("ada", "Set Password…");

    type_into(&mut harness, Role::PasswordInput, "Password", "   ");

    assert!(
        harness
            .query_by_label("The password cannot be only blanks.")
            .is_some()
    );
}

/// The dialog opened before the plan started, so its button says why it
/// waits.
#[test]
fn set_password_now_says_why_it_waits_while_a_plan_runs() {
    let mut harness = from_menu("ada", "Set Password…");
    type_into(&mut harness, Role::PasswordInput, "Password", "s3cret");
    type_into(
        &mut harness,
        Role::PasswordInput,
        "Repeat the password",
        "s3cret",
    );

    harness.state_mut().fixture.busy = true;
    harness.run();

    assert!(
        harness
            .query_by_label("Waits until the changes being applied are done.")
            .is_some()
    );
}

/// The queue refuses both beside the removal.
#[test]
fn an_account_queued_for_removal_offers_no_password_and_no_lock() {
    let snapshot = system();
    let mut changes = ChangeSet::default();
    changes.want::<RemovedUsers>(name("ada"), HomeFolder::Keep.into(), &snapshot);
    let mut harness = page_with_queue(snapshot, unlocked(), changes);

    harness.get_by_label("More actions for ada").click();
    harness.run();

    assert!(harness.query_by_label("Groups…").is_some());
    for entry in ["Set Password…", "Queue Lock"] {
        assert!(harness.query_by_label(entry).is_none(), "{entry}");
    }
}

/// The helper refuses both, so the menu does not offer them.
#[test]
fn a_system_account_offers_no_password_and_no_unlock() {
    let mut harness = page(unlocked());
    harness
        .get_by_role_and_label(Role::Button, "Regular Users Only")
        .click();
    harness.run();
    harness.get_by_label("More actions for http").click();
    harness.run();

    assert!(harness.query_by_label("Groups…").is_some());
    for entry in [
        "Set Password…",
        "Queue Unlock",
        "Queue Lock",
        "Lock: state not known",
    ] {
        assert!(harness.query_by_label(entry).is_none(), "{entry}");
    }
}

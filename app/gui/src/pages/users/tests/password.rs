use std::collections::BTreeMap;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::ChangeSet;
use toolbox_core::domains::RemovedUsers;
use toolbox_core::features::users::run::{PageRun, RunKind, RunPhase};
use toolbox_core::testing::Queue as _;
use toolbox_plan::{HomeFolder, MAX_PASSWORD_BYTES, Toggle};
use toolbox_services::locks::Locks;

use super::dialogs::type_into;
use super::{from_menu, name, page, page_with_queue, system, unlocked};
use crate::users::Users;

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
    for entry in ["Set Password…", "Lock"] {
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
    for entry in ["Set Password…", "Unlock", "Lock", "Lock: state not known"] {
        assert!(harness.query_by_label(entry).is_none(), "{entry}");
    }
}

#[test]
fn a_short_password_is_taken_with_a_note() {
    const SHORT: &str = "This password is short. Eight characters or more are harder to guess.";
    let mut harness = from_menu("ada", "Set Password…");
    assert!(harness.query_by_label(SHORT).is_none());

    type_into(&mut harness, Role::PasswordInput, "Password", "s3cret");
    type_into(
        &mut harness,
        Role::PasswordInput,
        "Repeat the password",
        "s3cret",
    );

    assert!(harness.query_by_label(SHORT).is_some());
    let set = harness.get_by_role_and_label(Role::Button, "Set Password Now");
    assert!(!set.accesskit_node().is_disabled());

    type_into(&mut harness, Role::PasswordInput, "Password", "-longer");
    assert!(harness.query_by_label(SHORT).is_none());
}

#[test]
fn tab_goes_from_the_password_to_its_repetition() {
    let mut harness = from_menu("ada", "Set Password…");
    type_into(&mut harness, Role::PasswordInput, "Password", "s3cret");

    harness.key_press(Key::Tab);
    harness.run();

    let repeat = harness.get_by_role_and_label(Role::PasswordInput, "Repeat the password");
    assert!(repeat.is_focused());
}

#[test]
fn one_button_shows_both_passwords() {
    let mut harness = from_menu("ada", "Set Password…");

    harness
        .get_by_role_and_label(Role::Button, "Show Password")
        .click();
    harness.run();

    for field in ["Password", "Repeat the password"] {
        let shown = harness.query_by_role_and_label(Role::TextInput, field);
        assert!(shown.is_some(), "{field}");
    }
}

#[test]
fn the_dialog_of_a_locked_account_says_that_a_password_unlocks_it() {
    let note = "The account ada is locked. A new password unlocks it.";
    assert!(
        from_menu("ada", "Set Password…")
            .query_by_label(note)
            .is_none()
    );

    let flags = BTreeMap::from([(name("ada"), Toggle::On)]);
    let mut harness = page(Users::showing(Locks::Known(flags), PageRun::None));
    harness.get_by_label("More actions for ada").click();
    harness.run();
    harness.get_by_label("Set Password…").click();
    harness.run();

    assert!(harness.query_by_label(note).is_some());
}

/// The message at the top right tells it, once.
#[test]
fn a_run_that_went_well_leaves_no_banner() {
    let shown = |phase| {
        let run = PageRun::Run {
            kind: RunKind::Password,
            user: name("ada"),
            phase,
        };

        let harness = page(Users::showing(Locks::NotAsked, run));
        harness
            .query_by_label_contains("The password of ada")
            .is_some()
    };

    assert!(shown(RunPhase::Failed));
    assert!(!shown(RunPhase::Done));
}

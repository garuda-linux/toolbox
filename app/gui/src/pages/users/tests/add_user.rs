use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::features::PlanEnd;
use toolbox_core::features::users::run::RunKind;

use super::dialogs::type_into;
use super::{name, page, sent, unlocked};
use crate::command::{AppCommand, Command, UsersCommand};
use crate::page_service::{PageService as _, PlanOwner as _};

fn login(harness: &super::Shown) -> String {
    harness
        .get_by_role_and_label(Role::TextInput, "User name")
        .value()
        .unwrap_or_default()
}

#[test]
fn the_full_name_proposes_the_login_until_it_is_typed() {
    let mut harness = page(unlocked());
    harness.get_by_label("Add User…").click();
    harness.run();

    type_into(&mut harness, Role::TextInput, "Full name", "Alan Turing");
    assert_eq!(login(&harness), "alan");

    type_into(&mut harness, Role::TextInput, "User name", "h");
    type_into(&mut harness, Role::TextInput, "Full name", " Jr");
    assert_eq!(login(&harness), "alanh");
}

/// The dialog closed when it sent the account. When the run fails it opens
/// again as it was sent, with both password fields empty.
#[test]
fn a_failed_new_account_opens_the_dialog_again_without_its_passwords() {
    let mut harness = page(unlocked());
    harness.get_by_label("Add User…").click();
    harness.run();
    type_into(&mut harness, Role::TextInput, "Full name", "Alan Turing");
    type_into(&mut harness, Role::PasswordInput, "Password", "s3cret");
    type_into(
        &mut harness,
        Role::PasswordInput,
        "Repeat the password",
        "s3cret",
    );
    harness.get_by_label("Add User Now").click();
    let users = &mut harness.state_mut().fixture.services.users;
    users.started(RunKind::NewAccount, name("alan"));
    harness.run();

    assert!(harness.query_by_label("Add User Now").is_none());

    harness.state_mut().fixture.services.users.plan_started();
    harness.run();
    harness
        .state_mut()
        .fixture
        .services
        .users
        .plan_finished(PlanEnd::Failed);
    harness.run();

    assert!(harness.query_by_label("Add User Now").is_some());
    assert_eq!(login(&harness), "alan");
    assert!(harness.query_by_label("Enter a password.").is_some());
}

#[test]
fn a_new_account_that_was_added_leaves_the_dialog_closed() {
    let mut harness = page(unlocked());
    harness.get_by_label("Add User…").click();
    harness.run();
    type_into(&mut harness, Role::TextInput, "User name", "alan");
    type_into(&mut harness, Role::PasswordInput, "Password", "s3cret");
    type_into(
        &mut harness,
        Role::PasswordInput,
        "Repeat the password",
        "s3cret",
    );
    harness.get_by_label("Add User Now").click();
    let users = &mut harness.state_mut().fixture.services.users;
    users.started(RunKind::NewAccount, name("alan"));
    harness.run();

    harness.state_mut().fixture.services.users.plan_started();
    harness.run();
    harness
        .state_mut()
        .fixture
        .services
        .users
        .plan_finished(PlanEnd::Succeeded);
    harness.run();

    assert!(harness.query_by_label("Add User Now").is_none());
}

/// The helper refuses a password for a service account.
#[test]
fn a_system_account_is_added_without_a_password() {
    let mut harness = page(unlocked());
    harness.get_by_label("Add User…").click();
    harness.run();
    type_into(&mut harness, Role::TextInput, "User name", "backup");
    harness.get_by_label("More Options").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::CheckBox, "System account")
        .click();
    harness.run();

    assert!(harness.query_by_label("Repeat the password").is_none());

    harness.get_by_label("Add User Now").click();
    harness.run();

    assert!(matches!(
        sent(&harness).as_slice(),
        [Command::App(AppCommand::Users(UsersCommand::AddUser {
            user: _,
            password: None
        }))]
    ));
}

/// The note is about the whole dialog, so it leads instead of reading as
/// the description of More options.
#[test]
fn the_note_that_the_user_is_added_at_once_leads_the_dialog() {
    let mut harness = page(unlocked());
    harness.get_by_label("Add User…").click();
    harness.run();

    let note = harness
        .get_by_label_contains("The user is created right away")
        .rect();

    let full_name = harness
        .get_by_role_and_label(Role::TextInput, "Full name")
        .rect();

    assert!(note.bottom() < full_name.top(), "{note:?} {full_name:?}");
}

/// A bidi override does not show in the field, so the reason names its kind.
#[test]
fn a_hidden_character_in_the_full_name_is_named_as_one() {
    let mut harness = page(unlocked());
    harness.get_by_label("Add User…").click();
    harness.run();
    type_into(&mut harness, Role::TextInput, "Full name", "Ada\u{202e}");

    assert!(
        harness
            .query_by_label_contains("another hidden character")
            .is_some()
    );
}

fn paste_into(harness: &mut super::Shown, role: Role, label: &str, text: &str) {
    harness.get_by_role_and_label(role, label).click();
    harness.run();
    harness.event(egui::Event::Paste(text.to_owned()));
    harness.run();
}

#[test]
fn a_line_break_pasted_into_a_name_or_password_is_refused() {
    for (role, label, text, says) in [
        (Role::TextInput, "Full name", "foo\nbar", "line break"),
        (Role::PasswordInput, "Password", "foo\r\nbar", "line break"),
        (
            Role::TextInput,
            "User name",
            "foo\nbar",
            "Only lowercase letters",
        ),
    ] {
        let mut harness = page(unlocked());
        harness.get_by_label("Add User…").click();
        harness.run();
        assert!(harness.query_by_label_contains(says).is_none(), "{label}");

        paste_into(&mut harness, role, label, text);

        assert!(harness.query_by_label_contains(says).is_some(), "{label}");
    }
}

#[test]
fn the_line_break_after_a_pasted_name_goes() {
    let mut harness = page(unlocked());
    harness.get_by_label("Add User…").click();
    harness.run();

    paste_into(&mut harness, Role::TextInput, "User name", "ada\n");

    assert_eq!(login(&harness), "ada");
}

/// Both boxes show or hide fields above themselves.
#[test]
fn a_box_that_hides_fields_keeps_the_focus() {
    let mut harness = page(unlocked());
    harness.get_by_label("Add User…").click();
    harness.run();
    harness.get_by_label("More Options").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::CheckBox, "No home folder")
        .focus();
    harness.run();

    let focused = |shown: &super::Shown, label: &str| {
        let row = shown.get_by_role_and_label(Role::CheckBox, label);
        row.accesskit_node().is_focused()
    };

    for label in ["No home folder", "System account"] {
        for press in 0_u8..2 {
            harness.key_press(Key::Space);
            harness.run();

            assert!(focused(&harness, label), "{label} after press {press}");
        }

        harness.key_press(Key::Tab);
        harness.run();
    }

    // The home field's line is gone now. Tab still reaches both boxes.
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(focused(&harness, "System account"), "Tab skipped the box");
}

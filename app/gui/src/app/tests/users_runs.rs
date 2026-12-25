//! A password or account run that another plan refuses says why on the page.

use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::users::run::PageRun;
use toolbox_plan::{HomeDirectory, Password, ShellPath, UserName};
use toolbox_state::Snapshot;
use toolbox_state::accounts::{Accounts, User};

use super::{launch, send, started};
use crate::app::{App, Setup};
use crate::apply::{ApplyHandle, PlanId, Report};
use crate::command::{AppCommand, UsersCommand};
use crate::page::PageId;
use crate::snapshot::{Probed, Reading};
use crate::waking::{Wake, Waking};

const SECRET: &str = "correct horse battery";

fn ada() -> UserName {
    UserName::new("ada").unwrap()
}

/// The Users page of a system with the account `ada`.
fn users_page() -> (Harness<'static, App>, Waking<Report>) {
    let mut snapshot = Snapshot::default();
    snapshot.insert(Accounts {
        users: vec![User {
            name: ada(),
            uid: 1000,
            gid: 1000,
            gecos: toolbox_text::plain(""),
            home: Ok(HomeDirectory::new("/home/ada").unwrap()),
            shell: Ok(ShellPath::new("/usr/bin/bash").unwrap()),
        }],
        groups: Vec::new(),
    });

    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        apply: Some(apply),
        ..Setup::default()
    });

    let app = harness.state_mut();
    app.state.page = PageId::Users;
    app.reading = Reading::Loaded(Arc::new(Probed {
        snapshot: Arc::new(snapshot),
        failed: Vec::new(),
    }));
    app.combine();
    harness.run();
    (harness, reports)
}

fn set_password() -> AppCommand {
    AppCommand::Users(UsersCommand::SetPassword {
        user: ada(),
        password: Password::new(SECRET.to_owned()).unwrap(),
    })
}

fn type_into(harness: &mut Harness<'_, App>, role: Role, label: &str, text: &str) {
    harness.get_by_role_and_label(role, label).focus();
    harness.run();
    harness.get_by_role_and_label(role, label).type_text(text);
    harness.run();
}

/// Adds `hopper` in the dialog, up to the frame that sent the account.
fn add_hopper(harness: &mut Harness<'_, App>) {
    harness.get_by_label("Add User…").click();
    harness.run();
    type_into(harness, Role::TextInput, "User name", "hopper");
    type_into(harness, Role::PasswordInput, "Password", SECRET);
    type_into(harness, Role::PasswordInput, "Repeat the password", SECRET);
    harness.get_by_label("Add User Now").click();
    harness.step();
    assert!(!harness.state().receiver.is_empty());
}

/// The reason names the account, nothing runs and no debug text of the app
/// has the password.
fn assert_refused(harness: &Harness<'_, App>, name: &str) {
    let text = format!("so nothing was changed for {name}");
    assert!(harness.query_by_label_contains(&text).is_some());
    assert_eq!(*harness.state().services.users.run(), PageRun::None);
    assert!(!format!("{:?}", harness.state()).contains(SECRET));
}

fn busy() -> Report {
    Report::Busy {
        plan: PlanId::new(1),
    }
}

/// `queue apply` runs in a terminal, which only the apply service knows.
#[test]
fn a_password_run_refused_late_says_why_on_the_page() {
    let (mut harness, reports) = users_page();
    send(&mut harness, set_password());
    harness.run();

    reports.send(busy());
    harness.run();

    assert_refused(&harness, "ada");
}

#[test]
fn a_password_run_refused_at_once_says_why_on_the_page() {
    let (mut harness, reports) = users_page();
    reports.send(started());
    harness.run();

    send(&mut harness, set_password());
    harness.run();

    assert_refused(&harness, "ada");
}

fn assert_reopened(harness: &Harness<'_, App>) {
    assert_refused(harness, "hopper");
    assert!(harness.query_by_label("Add User Now").is_some());
    let name = harness.get_by_role_and_label(Role::TextInput, "User name");
    assert_eq!(name.value().as_deref(), Some("hopper"));
}

#[test]
fn a_new_account_refused_late_opens_its_form_again() {
    let (mut harness, reports) = users_page();
    add_hopper(&mut harness);
    harness.run();
    assert!(harness.query_by_label("Add User Now").is_none());

    reports.send(busy());
    harness.run();

    assert_reopened(&harness);
}

/// Another plan started in the frame of the click.
#[test]
fn a_new_account_refused_at_once_opens_its_form_again() {
    let (mut harness, reports) = users_page();
    add_hopper(&mut harness);

    reports.send(started());
    harness.run();

    assert_reopened(&harness);
}

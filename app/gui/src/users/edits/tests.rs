use std::collections::BTreeSet;

use toolbox_core::ChangeSet;
use toolbox_core::features::users::Refusal;
use toolbox_core::features::users::account::AccountEdit;
use toolbox_core::features::users::run::{PageRun, RunKind};
use toolbox_plan::{
    AccountKind, FullName, HomeFolder, NewHome, NewUser, NewUserParts, Password, UserName,
};
use toolbox_state::Snapshot;

use crate::command::{AppCommand, Command, UserEdit, UsersCommand};
use crate::page::PageId;
use crate::page_service::{Answer, Output, Owner, PageService as _};
use crate::users::Users;

fn remove(name: &str) -> AppCommand {
    AppCommand::Users(UsersCommand::Edit(UserEdit::Remove {
        user: UserName::new(name).unwrap(),
        home: HomeFolder::Keep,
    }))
}

/// Before the accounts are read, nothing about them is queued.
#[test]
fn a_removal_before_the_accounts_are_read_is_refused_with_the_name() {
    let mut users = Users::default();

    let handled = users.handle(&remove("ada"), &ChangeSet::default(), &Snapshot::default());

    assert!(handled.queued().is_none());
    let refused = users.refusal().unwrap();
    assert_eq!(refused.refusal, Refusal::Unavailable);
    assert_eq!(refused.subject, "ada");
}

/// The Edit dialog's fields come as one command, so one refusal names
/// the account and nothing of the edit is queued.
#[test]
fn a_refused_account_edit_queues_none_of_its_parts() {
    let mut users = Users::default();
    let edit = AppCommand::Users(UsersCommand::Edit(UserEdit::Set {
        user: UserName::new("ada").unwrap(),
        edit: AccountEdit {
            full_name: Some(FullName::new("Ada King").unwrap()),
            ..AccountEdit::default()
        },
    }));

    let handled = users.handle(&edit, &ChangeSet::default(), &Snapshot::default());

    assert!(handled.queued().is_none());
    let refused = users.refusal().unwrap();
    assert_eq!(refused.refusal, Refusal::Unavailable);
    assert_eq!(refused.subject, "ada");
}

#[test]
fn dismissing_takes_the_refusal_away() {
    let mut users = Users::default();
    users.handle(&remove("ada"), &ChangeSet::default(), &Snapshot::default());

    let other = users.receive(
        &AppCommand::DismissRefusal(PageId::Locales),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(!other.is_taken());
    assert!(users.refusal().is_some());

    let handled = users.receive(
        &AppCommand::DismissRefusal(PageId::Users),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(handled.is_taken());
    assert!(users.refusal().is_none());
}

/// A lock set outside the app shows in no probe, so the page reads the
/// flags and App the system.
#[test]
fn refresh_reads_the_flags_and_asks_for_the_system() {
    let mut users = Users::default();

    let handled = users.handle(
        &AppCommand::Users(UsersCommand::Refresh),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(handled.is_taken());
    assert_eq!(handled.asked(), [AppCommand::ReadSystem]);
}

#[test]
fn dismissing_the_run_forgets_it() {
    let mut users = Users::default();
    users.started(RunKind::Password, UserName::new("ada").unwrap());

    let handled = users.handle(
        &AppCommand::Users(UsersCommand::DismissRun),
        &ChangeSet::default(),
        &Snapshot::default(),
    );

    assert!(handled.is_taken());
    assert_eq!(users.run(), &PageRun::None);
}

/// The plan carries the password to the apply service, and a log of the
/// answer must not show it.
#[test]
fn a_new_account_runs_beside_the_page_and_its_answer_hides_the_password() {
    let secret = "correct horse battery";
    let account = NewUser::new(NewUserParts {
        name: UserName::new("hopper").unwrap(),
        full_name: FullName::new("Grace Hopper").unwrap(),
        shell: None,
        groups: BTreeSet::new(),
        home: NewHome::Standard,
        uid: None,
        kind: AccountKind::Person,
    })
    .unwrap();

    let mut users = Users::default();
    let add = AppCommand::Users(UsersCommand::AddUser {
        user: Box::new(account),
        password: Some(Password::new(secret.to_owned()).unwrap()),
    });

    let handled = users.handle(&add, &ChangeSet::default(), &Snapshot::default());

    let [answer @ AppCommand::Answer(Answer::Run(run))] = handled.asked() else {
        panic!("the account does not run: {handled:?}");
    };

    assert_eq!((run.owner, run.output), (Owner::Users, Output::Page));
    assert_eq!(run.plan.steps().len(), 2);
    assert!(!format!("{handled:?}").contains(secret));
    assert!(!Command::App(answer.clone()).for_log().contains(secret));
}

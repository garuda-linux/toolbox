//! The problems a read of a file ends with, as codes the window words.

use std::fs;
use std::path::Path;

use toolbox_core::features::PlanEnd;
use toolbox_core::features::configs::session::{Phase, ProblemCode, Session};
use toolbox_plan::{ConfigFilePath, EditCopy, PlannedAction, UserAction};
use toolbox_system::ConfigReadError;
use toolbox_system::pkexec::HelperError;

use super::{Configs, Machine, configs, configs_on, is_editor, only, settle};
use crate::configs::jobs::{problem_of, stopped};
use crate::page_service::{PageService as _, PlanOwner as _};
use crate::testing::until;

/// The helper's sentence is a code the window words, and only the words the
/// helper printed stay as the detail.
#[test]
fn a_helper_failure_names_its_cause_and_keeps_the_helpers_words() {
    let ended = problem_of(ConfigReadError::Failed(HelperError::Ended {
        code: Some(3_i32),
        words: "no key".to_owned(),
    }));

    let unreadable = problem_of(ConfigReadError::Failed(HelperError::Unreadable));

    assert_eq!(
        [
            (ended.code, ended.detail().as_ref()),
            (unreadable.code, unreadable.detail().as_ref())
        ],
        [
            (ProblemCode::HelperEnded, "no key"),
            (ProblemCode::HelperUnreadable, "")
        ]
    );
}

#[test]
fn a_cancelled_read_and_a_stopped_worker_bring_no_english_detail() {
    let cancelled = problem_of(ConfigReadError::Cancelled);
    let worker = stopped();

    assert_eq!(
        [
            (cancelled.code, cancelled.detail().as_ref()),
            (worker.code, worker.detail().as_ref())
        ],
        [(ProblemCode::Cancelled, ""), (ProblemCode::Failed, "")]
    );
}

/// The helper would refuse the write, so the edit fails before the editor
/// starts.
#[test]
fn a_link_to_a_file_that_is_never_written_fails_before_the_editor() {
    let machine = Machine {
        leads_to: Some(ConfigFilePath::new("/etc/sudoers").unwrap()),
        ..Machine::default()
    };

    let (_runtime, _machine, _folder, mut configs) = configs_on(machine);
    configs.open();
    settle(&mut configs, |configs, _| configs.listing().is_some());

    assert_eq!(configs.edit(&"grub".parse().unwrap()), Ok(None));
    let taken = settle(&mut configs, |configs, _| {
        configs.session().phase() == Phase::Failed
    });

    assert!(!taken.acts.iter().any(is_editor));
    assert_eq!(problem(&configs).0, ProblemCode::NotWritable);
}

/// The page shows a problem's detail as the system's own words, so the
/// app's own reasons are codes with a Fluent text instead.
#[test]
fn a_file_of_the_user_without_a_home_folder_fails_with_a_code_of_its_own() {
    let (_runtime, _machine, _folder, mut configs) = configs();
    configs.open();
    settle(&mut configs, |configs, _| configs.listing().is_some());

    assert_eq!(configs.edit(&"fish".parse().unwrap()), Ok(None));
    settle(&mut configs, |configs, _| {
        configs.session().phase() == Phase::Failed
    });

    assert_eq!(problem(&configs), (ProblemCode::NoHome, String::new()));
}

/// Edits the GRUB file until the edit failed. The editor leaves what
/// `edit` makes of the copy.
fn fails_after(configs: &mut Configs, edit: impl FnOnce(&Path)) -> EditCopy {
    configs.open();
    settle(configs, |configs, _| configs.listing().is_some());
    assert_eq!(configs.edit(&"grub".parse().unwrap()), Ok(None));

    let taken = settle(configs, |_, taken| taken.acts.iter().any(is_editor));
    let copy = taken
        .acts
        .iter()
        .find_map(|act| match only(act) {
            Some(PlannedAction::User(UserAction::EditFile { editor: _, copy })) => Some(copy),
            _ => None,
        })
        .unwrap()
        .clone();

    edit(Path::new(copy.as_str()));
    assert_eq!(configs.plan_started(), []);
    assert_eq!(configs.plan_finished(PlanEnd::Succeeded), []);
    settle(configs, |configs, _| {
        configs.session().phase() == Phase::Failed
    });

    copy
}

fn problem(configs: &Configs) -> (ProblemCode, String) {
    let Session::Failed(_, problem) = configs.session() else {
        panic!("no failure: {:?}", configs.session());
    };

    (problem.code, problem.detail().into_owned())
}

/// The user learns that the edit is at fault and where it is, also after
/// the window closed.
#[test]
fn an_edit_that_is_no_text_is_kept_and_named() {
    let (_runtime, _machine, _folder, mut configs) = configs();
    let copy = fails_after(&mut configs, |copy| {
        fs::write(copy, b"\xff\xfe").unwrap();
    });

    assert_eq!(
        problem(&configs),
        (ProblemCode::EditNotText, copy.as_str().to_owned())
    );

    configs.dismiss();
    configs.leave();
    assert!(fs::read(copy.as_str()).unwrap().starts_with(b"\xff\xfe"));
}

/// A folder in the copy's place stands for any copy that is there and
/// cannot be read.
#[test]
fn an_edit_that_cannot_be_read_back_is_kept_and_named() {
    let (_runtime, _machine, _folder, mut configs) = configs();
    let copy = fails_after(&mut configs, |copy| {
        fs::remove_file(copy).unwrap();
        fs::create_dir_all(copy).unwrap();
    });

    assert_eq!(
        problem(&configs),
        (ProblemCode::EditUnread, copy.as_str().to_owned())
    );

    configs.dismiss();
    configs.leave();
    assert!(Path::new(copy.as_str()).exists());
}

/// Nothing is left to keep, so no path is named.
#[test]
fn a_copy_that_is_gone_ends_the_edit_with_its_folder() {
    let (_runtime, _machine, _folder, mut configs) = configs();
    let copy = fails_after(&mut configs, |copy| fs::remove_file(copy).unwrap());
    let (code, detail) = problem(&configs);

    assert_eq!(code, ProblemCode::CopyFailed);
    assert!(!detail.contains(copy.as_str()), "{detail}");

    let own = Path::new(copy.as_str()).parent().unwrap();
    until("the folder of the copy stayed", || !own.exists());
}

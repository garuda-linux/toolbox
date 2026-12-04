//! The problems a read of a file ends with, as codes the window words.

use toolbox_core::features::configs::session::{Phase, ProblemCode};
use toolbox_plan::ConfigFilePath;
use toolbox_system::ConfigReadError;
use toolbox_system::pkexec::HelperError;

use super::{Machine, configs, configs_on, is_editor, settle};
use crate::configs::jobs::{problem_of, stopped};

/// The helper's sentence is a code the window words, and only the words the
/// helper printed stay as the detail.
#[test]
fn a_helper_failure_names_its_cause_and_keeps_the_helpers_words() {
    let ended = problem_of(ConfigReadError::Failed(HelperError::Ended {
        code: Some(3_i32),
        words: "no key".to_owned(),
    }));

    let timed_out = problem_of(ConfigReadError::Failed(HelperError::TimedOut));

    assert_eq!(
        [
            (ended.code, ended.detail().as_ref()),
            (timed_out.code, timed_out.detail().as_ref())
        ],
        [
            (ProblemCode::HelperEnded, "no key"),
            (ProblemCode::HelperTimedOut, "")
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
    assert_eq!(
        configs.session().problem().map(|problem| problem.code),
        Some(ProblemCode::NotWritable)
    );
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

    let problem = configs.session().problem().unwrap();
    assert_eq!(
        (problem.code, problem.detail().as_ref()),
        (ProblemCode::NoHome, "")
    );
}

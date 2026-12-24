use core::sync::atomic::AtomicBool;
use core::time::Duration;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

use toolbox_plan::protocol::ReadKind;
use toolbox_plan::{Toggle, UserName};

use super::{HelperLocks, LockError, LockSource as _, parse};
use crate::HelperReads;
use crate::pkexec::{HelperError, Refusal};
use crate::test_support::runnable_script;

/// Runs its script in place of pkexec and the helper.
struct Script(PathBuf);

impl HelperReads for Script {
    fn read_command(&self, _kind: ReadKind) -> Command {
        Command::new(&self.0)
    }
}

fn helper(path: PathBuf) -> HelperLocks {
    HelperLocks(Arc::new(Script(path)))
}

#[test]
fn the_answer_becomes_a_map_of_flags() {
    let locks = parse(
        "{\"locks\":[{\"user\":\"ada\",\"locked\":false},{\"user\":\"guest\",\"locked\":true}]}\n",
    )
    .unwrap();

    assert_eq!(
        locks.get(&UserName::new("ada").unwrap()),
        Some(&Toggle::Off)
    );
    assert_eq!(
        locks.get(&UserName::new("guest").unwrap()),
        Some(&Toggle::On)
    );
    assert_eq!(locks.len(), 2);
}

#[test]
fn anything_else_is_no_answer() {
    for answer in [
        "",
        "not json",
        "{\"locks\":[{\"user\":\"Bad Name\",\"locked\":true}]}",
        "{\"locks\":[{\"user\":\"ada\",\"locked\":\"$y$hash\"}]}",
        "{\"other\":1}",
    ] {
        assert_eq!(parse(answer), None, "{answer}");
    }
}

#[test]
fn a_helper_that_cannot_start_or_fails_leaves_the_flags_unknown() {
    let missing = helper(PathBuf::from("/nonexistent/helper"));

    assert!(matches!(
        missing.locks(&Arc::default()).unwrap_err(),
        LockError::Failed(HelperError::Missing | HelperError::Start(_))
    ));

    let folder = tempfile::tempdir().unwrap();

    assert!(matches!(
        refusing(folder.path(), "cannot answer shadow-locks", 1)
            .locks(&Arc::default())
            .unwrap_err(),
        LockError::Failed(HelperError::Ended { code: Some(1_i32), words }) if words.contains("cannot answer")
    ));
}

/// A script standing in for pkexec or the helper behind it.
fn refusing(folder: &Path, stderr: &str, code: i32) -> HelperLocks {
    let script = folder.join(format!("helper-{code}-{}", stderr.len()));

    runnable_script(&script, &format!("printf '%s' '{stderr}' >&2\nexit {code}"));
    helper(script)
}

/// 127 without words is a denial, so this answer needs both the code and
/// the words.
#[test]
fn a_refusal_of_pkexec_is_told_by_its_code_and_words() {
    let folder = tempfile::tempdir().unwrap();
    let stderr = include_str!("../pkexec/fixtures/no-agent-found.stderr");

    assert_eq!(
        refusing(folder.path(), stderr, 127).locks(&Arc::default()),
        Err(LockError::Refused(Refusal::NoAgent))
    );
}

/// A cut answer could read as fewer accounts, so a long one is no answer.
#[test]
fn an_answer_past_the_cap_leaves_the_flags_unknown() {
    let folder = tempfile::tempdir().unwrap();
    let script = folder.path().join("helper");

    runnable_script(&script, "head -c 2000000 /dev/zero");

    let locks = helper(script);

    assert!(matches!(
        locks.locks(&Arc::default()).unwrap_err(),
        LockError::Failed(HelperError::TooLong)
    ));
}

#[test]
fn a_set_flag_ends_the_wait_for_the_helper() {
    let folder = tempfile::tempdir().unwrap();
    let script = folder.path().join("helper");

    // An open password dialog that nobody answers.
    runnable_script(&script, "sleep 30");

    let started = Instant::now();

    assert_eq!(
        helper(script).locks(&Arc::new(AtomicBool::new(true))),
        Err(LockError::Failed(HelperError::Stopped))
    );
    assert!(started.elapsed() < Duration::from_secs(20));
}

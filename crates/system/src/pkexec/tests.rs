use core::sync::atomic::AtomicBool;
use std::process::Command;
use std::sync::Arc;

use toolbox_exec::Captured;
use toolbox_state::diagnostics;

use super::{HelperError, HelperRun, Refusal, ask, reason, refusal, sorted};
use crate::test_support::fake_program;

const LIMIT: usize = 1 << 20;

fn asked(stdout: &str, stderr: &str, code: u8, limit: usize) -> HelperRun {
    let (_folder, program) = fake_program(stdout, stderr, code);

    ask(&mut Command::new(program), limit, &Arc::default())
}

#[test]
fn a_helper_run_is_answered_refused_or_failed_with_its_words() {
    assert_eq!(
        asked("{\"a\":1}\n", "", 0, LIMIT),
        HelperRun::Answered("{\"a\":1}\n".to_owned())
    );
    assert_eq!(
        asked("", "", 126, LIMIT),
        HelperRun::Refused(diagnostics::Refusal::Dismissed)
    );
    assert_eq!(
        asked("", "garuda-toolbox-helper: no such file", 1, LIMIT),
        HelperRun::Failed(HelperError::Ended {
            code: Some(1_i32),
            words: "garuda-toolbox-helper: no such file".to_owned(),
        })
    );
}

/// The answer of a broken or hostile helper never fills the memory.
#[test]
fn an_answer_past_the_limit_fails() {
    assert_eq!(
        asked("0123456789\n0123456789\n", "", 0, 8),
        HelperRun::Failed(HelperError::TooLong)
    );
}

#[test]
fn a_missing_helper_and_a_cancel_are_told_apart() {
    assert!(matches!(
        ask(
            &mut Command::new("/nonexistent/pkexec"),
            LIMIT,
            &Arc::default()
        ),
        HelperRun::Failed(HelperError::Missing)
    ));
    assert_eq!(
        ask(
            Command::new("/bin/sh").args(["-c", "sleep 30"]),
            LIMIT,
            &Arc::new(AtomicBool::new(true))
        ),
        HelperRun::Cancelled
    );
}

/// The process group in a line of `/proc/<pid>/stat`.
fn group_of(stat: &str) -> &str {
    stat.split_whitespace().nth(4).unwrap()
}

/// sudo turns the echo off for the password. In a group of its own the
/// terminal stops it for that, and the password shows.
#[test]
fn the_program_that_asks_for_the_password_stays_in_the_foreground() {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "read -r stat < /proc/$$/stat; echo \"$stat\""]);

    let HelperRun::Answered(program) = ask(&mut command, LIMIT, &Arc::default()) else {
        panic!("the shell did not run");
    };

    let own = std::fs::read_to_string("/proc/self/stat").unwrap();
    assert_eq!(group_of(&program), group_of(&own));
}

/// Rows without program text, so only the exit code decides.
#[test]
fn the_exit_code_alone_decides_without_words() {
    for (code, expected) in [
        (Some(0_i32), None),
        (None, None),
        (Some(126_i32), Some(Refusal::Dismissed)),
        (Some(127_i32), Some(Refusal::Denied)),
    ] {
        assert_eq!(refusal(code, ""), expected, "{code:?}");
    }
}

/// How a helper with exit code `code` and the words `stderr` is sorted.
fn ended(code: i32, stderr: &str) -> HelperRun {
    sorted(Ok(Captured {
        output: String::new(),
        errors: stderr.to_owned(),
        code: Some(code),
        truncated: false,
    }))
}

/// pkexec's own answers, captured in a Garuda VM and the Garuda desktop VM.
/// Plasma's agent answers a Cancel like a wrong password, not with 126.
#[test]
fn real_pkexec_refusals_are_told_apart() {
    for (code, stderr, expected) in [
        (
            include_str!("fixtures/no-agent.code"),
            include_str!("fixtures/no-agent.stderr"),
            Refusal::NoAgent,
        ),
        (
            include_str!("fixtures/missing-program.code"),
            include_str!("fixtures/missing-program.stderr"),
            Refusal::HelperMissing,
        ),
        (
            include_str!("fixtures/not-authorized.code"),
            include_str!("fixtures/not-authorized.stderr"),
            Refusal::Denied,
        ),
        (
            include_str!("fixtures/not-setuid.code"),
            include_str!("fixtures/not-setuid.stderr"),
            Refusal::Broken,
        ),
        (
            include_str!("fixtures/polkit-down.code"),
            include_str!("fixtures/polkit-down.stderr"),
            Refusal::NoAgent,
        ),
        (
            include_str!("fixtures/dismissed.code"),
            include_str!("fixtures/dismissed.stderr"),
            Refusal::Denied,
        ),
        (
            include_str!("fixtures/no-agent-found.code"),
            include_str!("fixtures/no-agent-found.stderr"),
            Refusal::NoAgent,
        ),
        (
            include_str!("fixtures/dead-parent.code"),
            include_str!("fixtures/dead-parent.stderr"),
            Refusal::Broken,
        ),
    ] {
        let code: i32 = code.trim().parse().unwrap();

        assert_eq!(
            refusal(Some(code), stderr),
            Some(expected),
            "{code} {stderr}"
        );

        let run = ended(code, stderr);

        if let HelperRun::Refused(refused) = run {
            assert_eq!(Refusal::from(refused), expected, "{code} {stderr}");
        } else {
            assert_eq!(expected, Refusal::Broken, "{run:?}");
            assert!(
                matches!(run, HelperRun::Failed(HelperError::Pkexec { words: _ })),
                "{run:?}"
            );
        }
    }
}

#[test]
fn a_broken_pkexec_tells_its_own_words() {
    assert_eq!(
        reason("pkexec must be setuid root\n"),
        "pkexec must be setuid root"
    );
    assert_eq!(
        reason("\nError executing command as another user: boom\n\nmore"),
        "Error executing command as another user: boom"
    );
}

#[test]
fn a_broken_pkexec_read_fails_with_its_words() {
    let run = asked("", "pkexec must be setuid root", 127, 1024);

    assert_eq!(
        run,
        HelperRun::Failed(HelperError::Pkexec {
            words: "pkexec must be setuid root".to_owned()
        })
    );
}

#[test]
fn only_a_missing_dialog_or_helper_is_no_matter_of_rights() {
    assert!(Refusal::Dismissed.not_authorized());
    assert!(Refusal::Denied.not_authorized());
    assert!(!Refusal::NoAgent.not_authorized());
    assert!(!Refusal::HelperMissing.not_authorized());
    assert!(!Refusal::Broken.not_authorized());
}

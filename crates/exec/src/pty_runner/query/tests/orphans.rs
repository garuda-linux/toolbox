use std::sync::Arc;

use toolbox_plan::procedure::{Command, Program};

use super::SHELL;
use crate::pty_runner::Environment;
use crate::pty_runner::query::{QueryError, QueryKind, run};

/// `pacman -Qdtq -- cowsay` and the other answers of the Lima VM, captured
/// as pacman printed them.
const ONE_ORPHAN_OUT: &str = include_str!("../fixtures/lima/pacman-qdtq-one-orphan.stdout");
const ONE_ORPHAN_ERR: &str = include_str!("../fixtures/lima/pacman-qdtq-one-orphan.stderr");
const ONE_ORPHAN_CODE: &str = include_str!("../fixtures/lima/pacman-qdtq-one-orphan.code");
const NOT_AN_ORPHAN_OUT: &str = include_str!("../fixtures/lima/pacman-qdtq-not-an-orphan.stdout");
const NOT_AN_ORPHAN_ERR: &str = include_str!("../fixtures/lima/pacman-qdtq-not-an-orphan.stderr");
const NOT_AN_ORPHAN_CODE: &str = include_str!("../fixtures/lima/pacman-qdtq-not-an-orphan.code");
const ORPHAN_AND_NOT_OUT: &str = include_str!("../fixtures/lima/pacman-qdtq-orphan-and-not.stdout");
const ORPHAN_AND_NOT_ERR: &str = include_str!("../fixtures/lima/pacman-qdtq-orphan-and-not.stderr");
const ORPHAN_AND_NOT_CODE: &str = include_str!("../fixtures/lima/pacman-qdtq-orphan-and-not.code");
const NOT_INSTALLED_OUT: &str = include_str!("../fixtures/lima/pacman-qdtq-not-installed.stdout");
const NOT_INSTALLED_ERR: &str = include_str!("../fixtures/lima/pacman-qdtq-not-installed.stderr");
const NOT_INSTALLED_CODE: &str = include_str!("../fixtures/lima/pacman-qdtq-not-installed.code");
const WARNED_OUT: &str = include_str!("../fixtures/garuda-vm/pacman-qdtq-config-warning.stdout");
const WARNED_ERR: &str = include_str!("../fixtures/garuda-vm/pacman-qdtq-config-warning.stderr");
const WARNED_CODE: &str = include_str!("../fixtures/garuda-vm/pacman-qdtq-config-warning.code");
const ORPHAN_AND_NOT_INSTALLED_OUT: &str =
    include_str!("../fixtures/lima/pacman-qdtq-orphan-and-not-installed.stdout");
const ORPHAN_AND_NOT_INSTALLED_ERR: &str =
    include_str!("../fixtures/lima/pacman-qdtq-orphan-and-not-installed.stderr");
const ORPHAN_AND_NOT_INSTALLED_CODE: &str =
    include_str!("../fixtures/lima/pacman-qdtq-orphan-and-not-installed.code");
const OPTIONALLY_REQUIRED_OUT: &str =
    include_str!("../fixtures/lima/pacman-qdtq-optionally-required.stdout");
const OPTIONALLY_REQUIRED_ERR: &str =
    include_str!("../fixtures/lima/pacman-qdtq-optionally-required.stderr");
const OPTIONALLY_REQUIRED_CODE: &str =
    include_str!("../fixtures/lima/pacman-qdtq-optionally-required.code");
const ORPHAN_AND_OPTIONAL_OUT: &str =
    include_str!("../fixtures/lima/pacman-qdtq-orphan-and-optional.stdout");
const ORPHAN_AND_OPTIONAL_ERR: &str =
    include_str!("../fixtures/lima/pacman-qdtq-orphan-and-optional.stderr");
const ORPHAN_AND_OPTIONAL_CODE: &str =
    include_str!("../fixtures/lima/pacman-qdtq-orphan-and-optional.code");
const AFTER_REMOVAL_OUT: &str = include_str!("../fixtures/lima/pacman-qdtq-after-removal.stdout");
const AFTER_REMOVAL_ERR: &str = include_str!("../fixtures/lima/pacman-qdtq-after-removal.stderr");
const AFTER_REMOVAL_CODE: &str = include_str!("../fixtures/lima/pacman-qdtq-after-removal.code");

/// A stand-in that prints `stdout` and `stderr` and exits with `code`,
/// asked about `asked` as `pacman -Qdtq --` gets them.
fn captured(stdout: &str, stderr: &str, code: &str, asked: &[&str]) -> Command {
    let script = format!(
        "printf '%s' {} ; printf '%s' {} >&2 ; exit {}",
        quoted(stdout),
        quoted(stderr),
        code.trim()
    );

    Command::new(Program::Pacman)
        .args(["-c", &script, "pacman", "-Qdtq", "--"])
        .args(asked.iter().copied())
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

fn orphans(command: &Command) -> Result<Vec<String>, QueryError> {
    run(
        SHELL,
        command,
        QueryKind::Orphans,
        Environment::Clean,
        &Arc::default(),
    )
}

#[test]
fn an_orphan_is_the_answer() {
    assert_eq!(
        orphans(&captured(
            ONE_ORPHAN_OUT,
            ONE_ORPHAN_ERR,
            ONE_ORPHAN_CODE,
            &["cowsay"]
        ))
        .unwrap(),
        ["cowsay"]
    );
}

#[test]
fn a_name_that_is_required_is_no_answer_with_code_one() {
    assert_eq!(
        orphans(&captured(
            NOT_AN_ORPHAN_OUT,
            NOT_AN_ORPHAN_ERR,
            NOT_AN_ORPHAN_CODE,
            &["bash"]
        ))
        .unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn the_orphans_among_several_names_are_printed_with_code_zero() {
    assert_eq!(
        orphans(&captured(
            ORPHAN_AND_NOT_OUT,
            ORPHAN_AND_NOT_ERR,
            ORPHAN_AND_NOT_CODE,
            &["cowsay", "bash"]
        ))
        .unwrap(),
        ["cowsay"]
    );
}

#[test]
fn a_name_that_is_not_installed_is_no_answer_with_code_one() {
    assert_eq!(
        orphans(&captured(
            NOT_INSTALLED_OUT,
            NOT_INSTALLED_ERR,
            NOT_INSTALLED_CODE,
            &["no-such-package-xyz"]
        ))
        .unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn the_orphans_among_names_with_one_not_installed_are_printed_with_code_one() {
    assert_eq!(
        orphans(&captured(
            ORPHAN_AND_NOT_INSTALLED_OUT,
            ORPHAN_AND_NOT_INSTALLED_ERR,
            ORPHAN_AND_NOT_INSTALLED_CODE,
            &["cowsay", "no-such-package-xyz"]
        ))
        .unwrap(),
        ["cowsay"]
    );
}

#[test]
fn an_optional_requirement_keeps_a_name_out_with_code_one() {
    assert_eq!(
        orphans(&captured(
            OPTIONALLY_REQUIRED_OUT,
            OPTIONALLY_REQUIRED_ERR,
            OPTIONALLY_REQUIRED_CODE,
            &["tree"]
        ))
        .unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn an_orphan_beside_an_optional_requirement_is_printed() {
    assert_eq!(
        orphans(&captured(
            ORPHAN_AND_OPTIONAL_OUT,
            ORPHAN_AND_OPTIONAL_ERR,
            ORPHAN_AND_OPTIONAL_CODE,
            &["cowsay", "tree"]
        ))
        .unwrap(),
        ["cowsay"]
    );
}

#[test]
fn a_name_removed_meanwhile_is_no_answer_with_code_one() {
    assert_eq!(
        orphans(&captured(
            AFTER_REMOVAL_OUT,
            AFTER_REMOVAL_ERR,
            AFTER_REMOVAL_CODE,
            &["cowsay"]
        ))
        .unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn printed_names_without_a_not_found_error_fail_with_code_one() {
    orphans(&captured(ONE_ORPHAN_OUT, "", "1", &["cowsay"])).unwrap_err();
}

#[test]
fn a_not_found_error_for_a_name_not_asked_fails() {
    orphans(&captured(
        "",
        "error: package 'bash' was not found\n",
        "1",
        &["cowsay"],
    ))
    .unwrap_err();
}

#[test]
fn any_other_error_fails_the_orphan_query() {
    orphans(&captured(
        "",
        "error: failed to open the database\n",
        "1",
        &["cowsay"],
    ))
    .unwrap_err();
}

/// pacman warns about its own config on standard error and still answers,
/// as with an unknown directive in a pacman.conf of the Garuda VM.
#[test]
fn a_warning_beside_the_answer_does_not_fail_the_orphan_query() {
    assert_eq!(
        orphans(&captured(WARNED_OUT, WARNED_ERR, WARNED_CODE, &["fuse2"])).unwrap(),
        ["fuse2"]
    );
}

/// Edit: the warning of the capture turned into an error line.
#[test]
fn an_error_line_with_code_zero_fails_the_orphan_query() {
    let errors = WARNED_ERR.replace("warning:", "error:");

    orphans(&captured(WARNED_OUT, &errors, WARNED_CODE, &["fuse2"])).unwrap_err();
}

#[test]
fn other_codes_fail_the_orphan_query() {
    orphans(&captured(ONE_ORPHAN_OUT, ONE_ORPHAN_ERR, "2", &["cowsay"])).unwrap_err();
    orphans(&captured("", "", "127", &["cowsay"])).unwrap_err();
}

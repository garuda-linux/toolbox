use std::fs;

use toolbox_exec::Policy;
use toolbox_plan::protocol::{MAX_READ_OUTPUT_BYTES, ReadKind};

use super::super::run_program;

#[test]
fn a_kind_without_a_program_runs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let error = run_program(
        dir.path(),
        ReadKind::ShadowLocks,
        &Policy::tail(MAX_READ_OUTPUT_BYTES),
    )
    .unwrap_err();

    assert_eq!(error.to_string(), "this kind runs no program");
}

#[test]
fn an_unstartable_program_is_an_error_not_an_answer() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("usr/bin/dmesg");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(&program, "#!/bin/sh\nexit 3\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o644)).unwrap();

    run_program(
        dir.path(),
        ReadKind::Dmesg,
        &Policy::tail(MAX_READ_OUTPUT_BYTES),
    )
    .unwrap_err();
}

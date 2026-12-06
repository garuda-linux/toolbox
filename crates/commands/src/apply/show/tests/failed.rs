use super::{
    FIRST, begun, exit_code_one, finished, output, plain_run, plan_finished, split, started,
};

/// This development host's pacman 7 (in a user namespace, with a scratch
/// database) while its lock file exists, as `script(1)` caught it.
const PACMAN_LOCKED: &str = include_str!("../fixtures/host/pacman-locked.pty");

#[test]
fn a_failed_step_keeps_its_last_lines_in_the_gutter() {
    let (out, errors) = split(
        &mut plain_run().plain(true),
        &[
            started(),
            begun(FIRST),
            output(PACMAN_LOCKED),
            finished(exit_code_one()),
            plan_finished(false),
        ],
    );

    assert!(
        out.contains(
            "│  error: failed to init transaction (unable to lock database)\n\
             │  error: could not lock database: File exists\n\
             │    if you're sure a package manager is not already\n\
             │    running, you can remove /tmp/pcap/db/db.lck\n\
             ✗ Refresh the keyring failed  4.2s\n"
        ),
        "{out}"
    );
    assert!(!errors.contains("lock database"), "not repeated: {errors}");
}

/// Standard output is a file or a pipe, so the error on the terminal
/// carries the step's last lines with it.
#[test]
fn a_failed_step_copies_its_last_lines_under_the_error_when_output_is_piped() {
    let (_, errors) = split(
        &mut plain_run().plain(true).copied(true),
        &[
            started(),
            begun(FIRST),
            output(PACMAN_LOCKED),
            finished(exit_code_one()),
            plan_finished(false),
        ],
    );

    assert!(
        errors.starts_with(
            "error: Refresh the keyring failed with exit code 1\n  \
             error: failed to init transaction (unable to lock database)\n  \
             error: could not lock database: File exists\n"
        ),
        "{errors}"
    );
    assert!(
        errors.ends_with("running, you can remove /tmp/pcap/db/db.lck\n"),
        "{errors}"
    );
}

use super::{
    FIRST, begun, exit_code_one, finished, output, plain_run, plan_finished, split, started,
};

/// This development host's pacman 7 (in a user namespace, with a scratch
/// database) while its lock file exists, as `script(1)` caught it.
const PACMAN_LOCKED: &str = include_str!("../fixtures/host/pacman-locked.pty");

const LOCK_HINT: &str = "hint: if no package manager runs, \
    `garuda-toolbox maintenance run remove-database-lock` removes the lock";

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
        errors.contains("running, you can remove /tmp/pcap/db/db.lck\n"),
        "{errors}"
    );
}

/// pacman's own advice is to delete the lock by hand, which breaks the
/// database when a package manager still runs. The hint names the task
/// that removes the lock only when no program holds it.
#[test]
fn a_locked_database_points_at_the_task_that_removes_the_lock() {
    for (plain, copied) in [(false, false), (true, false), (true, true)] {
        let (_, errors) = split(
            &mut plain_run().plain(plain).copied(copied),
            &[
                started(),
                begun(FIRST),
                output(PACMAN_LOCKED),
                finished(exit_code_one()),
                plan_finished(false),
            ],
        );

        assert!(
            errors.ends_with(&format!("\n{LOCK_HINT}\n")),
            "plain {plain}, copied {copied}: {errors}"
        );
    }
}

#[test]
fn a_step_that_failed_for_another_reason_gets_no_lock_hint() {
    let (_, errors) = split(
        &mut plain_run().plain(true),
        &[
            started(),
            begun(FIRST),
            output("error: target not found: nosuchpackage\r\n"),
            finished(exit_code_one()),
            plan_finished(false),
        ],
    );

    assert!(!errors.contains("remove-database-lock"), "{errors}");
}

use std::fs::File;
use std::os::unix::process::CommandExt as _;
use std::process::Command;

use super::open_terminal;

/// Set in the copy of this test binary that the test starts as the leader
/// of a new session.
const LEADER: &str = "TOOLBOX_PTY_SESSION_LEADER";

/// The app may lead a session without a terminal: an autostart, or
/// `setsid -f garuda-toolbox`. A terminal it opens for a program must not
/// become its own, or the program could not take it and the app would get
/// the terminal's hangup.
#[test]
fn a_session_leader_that_opens_a_terminal_does_not_take_it() {
    if std::env::var_os(LEADER).is_some() {
        let _terminal = open_terminal().unwrap();

        // `/dev/tty` opens only for a process with a controlling terminal.
        File::open("/dev/tty").unwrap_err();
        return;
    }

    let mut leader = Command::new(std::env::current_exe().unwrap());

    leader
        .args([
            "--exact",
            "spawn::tests::a_session_leader_that_opens_a_terminal_does_not_take_it",
        ])
        .env(LEADER, "1");

    #[expect(
        unsafe_code,
        reason = "pre_exec runs in the child between fork and exec"
    )]
    // SAFETY: setsid is async-signal-safe and touches no memory.
    unsafe {
        leader.pre_exec(|| Ok(rustix::process::setsid().map(drop)?));
    }

    let output = leader.output().unwrap();

    assert!(
        output.status.success(),
        "{:?} {}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

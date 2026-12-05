use core::time::Duration;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use rustix::process::Pid;

use super::{AgentError, Pkttyagent, TtyAgents as _};

/// A stand-in for pkttyagent: `body` runs under `sh` with the arguments
/// written to `args` and its own pid to `pid` first.
fn stand_in(dir: &Path, body: &str) -> PathBuf {
    let program = dir.join("pkttyagent");
    let args = dir.join("args");
    let pid = dir.join("pid");
    let script = format!(
        "#!/bin/sh\necho \"$*\" > '{}'\necho $$ > '{}'\n{body}\n",
        args.display(),
        pid.display()
    );

    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

fn alive(dir: &Path) -> bool {
    let pid: i32 = fs::read_to_string(dir.join("pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();

    rustix::process::test_kill_process(Pid::from_raw(pid).unwrap()).is_ok()
}

fn own() -> Pid {
    rustix::process::getpid()
}

#[test]
fn a_registered_agent_runs_for_the_process_until_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let program = stand_in(dir.path(), "exec 1>&-\nexec sleep 60");

    let agent = Pkttyagent::new(program, Duration::from_secs(5))
        .start(own())
        .unwrap();

    let args = fs::read_to_string(dir.path().join("args")).unwrap();
    assert_eq!(
        args.trim(),
        format!("--process {} --fallback --notify-fd 1", own())
    );
    assert!(alive(dir.path()));

    drop(agent);
    assert!(!alive(dir.path()));
}

#[test]
fn a_refused_registration_names_pkttyagents_words() {
    let dir = tempfile::tempdir().unwrap();
    let program = stand_in(
        dir.path(),
        "echo 'Error registering authentication agent: no session' >&2\nexit 127",
    );

    let error = Pkttyagent::new(program, Duration::from_secs(5))
        .start(own())
        .err()
        .unwrap();

    match error {
        AgentError::NotRegistered { words } => {
            assert_eq!(words, "Error registering authentication agent: no session");
        }
        other @ (AgentError::NotStarted(_) | AgentError::TimedOut(_)) => {
            panic!("not registered: {other:?}")
        }
    }
}

#[test]
fn a_missing_pkttyagent_does_not_start() {
    let error = Pkttyagent::new("/nonexistent/pkttyagent", Duration::from_secs(5))
        .start(own())
        .err()
        .unwrap();

    assert!(matches!(error, AgentError::NotStarted(_)), "{error:?}");
}

#[test]
fn an_agent_that_never_registers_is_stopped_after_the_wait() {
    let dir = tempfile::tempdir().unwrap();
    let program = stand_in(dir.path(), "exec sleep 60");

    let error = Pkttyagent::new(program, Duration::from_millis(200))
        .start(own())
        .err()
        .unwrap();

    assert!(matches!(error, AgentError::TimedOut(_)), "{error:?}");
    assert!(!alive(dir.path()));
}

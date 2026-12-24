use core::time::Duration;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use rustix::process::{Pid, Signal};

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

/// Ctrl+\ reaches the whole foreground process group, the agent too. Its
/// default would end the agent with a core dump.
#[test]
fn the_agent_shrugs_off_ctrl_backslash() {
    let dir = tempfile::tempdir().unwrap();

    // sh itself ignores SIGQUIT, sleep keeps the default it was given.
    let program = stand_in(dir.path(), "exec 1>&-\nexec sleep 60");
    let _agent = Pkttyagent::new(program, Duration::from_secs(5))
        .start(own(), || false)
        .unwrap();

    let pid = fs::read_to_string(dir.path().join("pid")).unwrap();
    let stat = format!("/proc/{}/stat", pid.trim());
    let pid = Pid::from_raw(pid.trim().parse().unwrap()).unwrap();

    while !fs::read_to_string(&stat).unwrap().contains("(sleep)") {
        std::thread::sleep(Duration::from_millis(5));
    }

    rustix::process::kill_process(pid, Signal::QUIT).unwrap();
    std::thread::sleep(Duration::from_millis(200));

    let state = fs::read_to_string(&stat).unwrap();
    assert!(!state.contains(") Z "), "{state}");
}

#[test]
fn a_registered_agent_runs_for_the_process_until_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let program = stand_in(dir.path(), "exec 1>&-\nexec sleep 60");

    let agent = Pkttyagent::new(program, Duration::from_secs(5))
        .start(own(), || false)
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
        .start(own(), || false)
        .err()
        .unwrap();

    match error {
        AgentError::NotRegistered { words } => {
            assert_eq!(words, "Error registering authentication agent: no session");
        }
        other @ (AgentError::NotStarted(_) | AgentError::TimedOut(_) | AgentError::Stopped) => {
            panic!("not registered: {other:?}")
        }
    }
}

/// The agent lives on, so it never closes its standard error.
#[test]
fn an_agent_that_warned_before_it_registered_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let program = stand_in(dir.path(), "echo 'a warning' >&2\nexec 1>&-\nexec sleep 60");

    let agent = Pkttyagent::new(program, Duration::from_secs(5))
        .start(own(), || false)
        .unwrap();

    assert!(alive(dir.path()));
    drop(agent);
}

/// Its standard output closes a moment before the agent ends.
#[test]
fn an_agent_that_ends_after_its_words_was_refused() {
    let dir = tempfile::tempdir().unwrap();
    let program = stand_in(
        dir.path(),
        "echo 'no session' >&2\nexec 1>&-\nsleep 0.3\nexit 127",
    );

    let error = Pkttyagent::new(program, Duration::from_secs(5))
        .start(own(), || false)
        .err()
        .unwrap();

    assert!(
        matches!(&error, AgentError::NotRegistered { words } if words == "no session"),
        "{error:?}"
    );
}

#[test]
fn a_missing_pkttyagent_does_not_start() {
    let error = Pkttyagent::new("/nonexistent/pkttyagent", Duration::from_secs(5))
        .start(own(), || false)
        .err()
        .unwrap();

    assert!(matches!(error, AgentError::NotStarted(_)), "{error:?}");
}

#[test]
fn an_agent_that_never_registers_is_stopped_after_the_wait() {
    let dir = tempfile::tempdir().unwrap();
    let program = stand_in(dir.path(), "exec sleep 60");

    let error = Pkttyagent::new(program, Duration::from_millis(200))
        .start(own(), || false)
        .err()
        .unwrap();

    assert!(matches!(error, AgentError::TimedOut(_)), "{error:?}");
    assert!(!alive(dir.path()));
}

/// Ctrl+C while polkit is slow must not wait for it.
#[test]
fn a_stop_ends_the_wait_for_the_registration() {
    let dir = tempfile::tempdir().unwrap();
    let program = stand_in(dir.path(), "exec sleep 60");

    let error = Pkttyagent::new(program, Duration::from_secs(50))
        .start(own(), || true)
        .err()
        .unwrap();

    assert!(matches!(error, AgentError::Stopped), "{error:?}");
    assert!(!alive(dir.path()));
}

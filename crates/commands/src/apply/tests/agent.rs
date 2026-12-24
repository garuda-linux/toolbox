use core::time::Duration;
use std::sync::Arc;

use tokio::process::Command as Process;
use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_plan::protocol::{Mode, Outcome};
use toolbox_services::apply::Launcher;
use toolbox_system::AgentError;

use super::{NO_AGENT, Refusing, helper, plan, terminal};
use crate::apply::carry_out;
use crate::out::{Out, OutputSettings};

/// A terminal whose text agent polkit did not register in time.
struct Unregistered(Arc<dyn Launcher>);

impl Launcher for Unregistered {
    fn command(&self) -> Process {
        self.0.command()
    }

    fn mode(&self) -> Mode {
        Mode::Run
    }

    fn prepare(&self) -> Result<(), Arc<AgentError>> {
        Err(Arc::new(AgentError::TimedOut(Duration::from_secs(30))))
    }

    fn fallback(&self) -> Option<Arc<dyn Launcher>> {
        self.0.fallback()
    }
}

fn run_unregistered(launcher: Arc<dyn Launcher>, json: bool) -> (Exit, String, String) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (mut out, mut errors) = (Vec::new(), Vec::new());

    let exit = carry_out(
        plan(),
        Confirm {
            yes: true,
            dry_run: false,
            json,
        },
        None,
        runtime.handle(),
        Arc::new(Unregistered(launcher)),
        &mut terminal(&[]),
        &mut Out::new(&mut out, OutputSettings::default()).with_errors(&mut errors),
    );

    let text = |bytes| String::from_utf8(bytes).unwrap();
    (exit, text(out), text(errors))
}

fn no_agent() -> Arc<Refusing> {
    Arc::new(Refusing {
        words: NO_AGENT,
        then: helper(Outcome::Succeeded),
    })
}

#[test]
fn an_agent_that_did_not_register_ends_the_change_with_its_reason() {
    let (exit, out, errors) = run_unregistered(no_agent(), false);

    assert_eq!(exit, Exit::Refused, "{out}");
    assert!(!out.contains("keyring refreshed"), "{out}");
    assert!(!out.contains("sudo"), "{out}");
    assert_eq!(
        errors,
        "error: not carried out: the password question could not be set up, \
         pkttyagent was not registered within 30s\n\
         hint: run it again, `systemctl status polkit` tells whether polkit works\n"
    );
}

#[test]
fn json_lines_name_an_agent_that_did_not_register_and_end() {
    let (exit, out, _) = run_unregistered(no_agent(), true);

    assert_eq!(exit, Exit::Refused, "{out}");
    let lines: Vec<&str> = out.lines().skip(1).collect();
    let [error, done] = lines.as_slice() else {
        panic!("{out}");
    };

    assert!(error.contains("pkttyagent was not registered"), "{error}");
    assert_eq!(*done, r#"{"schema":1,"event":"done","ok":false}"#);
}

/// The agent of a desktop session asks, so the text agent is not missed.
#[test]
fn a_desktop_agent_asks_without_the_text_agent() {
    let (exit, out, errors) = run_unregistered(helper(Outcome::Succeeded), false);

    assert_eq!(exit, Exit::Success, "{out}");
    assert!(out.contains("keyring refreshed"), "{out}");
    assert_eq!(errors, "");
}

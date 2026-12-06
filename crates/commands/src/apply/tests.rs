mod cancel;
mod json;

use std::collections::VecDeque;
use std::sync::Arc;

use tokio::process::Command as Process;
use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::confirm::Prompt;
use toolbox_plan::protocol::{Event, Failure, Mode, Outcome, encode};
use toolbox_plan::{
    Plan, Questions, RemoteAction, RootAction, StepId, Upgrader, UserAction, VariantArray as _,
};
use toolbox_services::apply::Launcher;

use super::carry_out;
use crate::out::{Out, OutputSettings};

struct Script(String);

impl Launcher for Script {
    fn command(&self) -> Process {
        let mut command = Process::new("sh");
        command.arg("-c").arg(&self.0);
        command
    }

    fn mode(&self) -> Mode {
        Mode::DryRun
    }
}

struct Answers {
    terminal: bool,
    answers: VecDeque<&'static str>,
}

impl Prompt for Answers {
    fn is_terminal(&self) -> bool {
        self.terminal
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        self.answers.pop_front().map(str::to_owned)
    }
}

struct Refusing {
    words: &'static str,
    then: Arc<Script>,
}

impl Launcher for Refusing {
    fn command(&self) -> Process {
        let mut command = Process::new("sh");
        command
            .arg("-c")
            .arg(format!("echo '{}' >&2; exit 127", self.words));
        command
    }

    fn mode(&self) -> Mode {
        Mode::Run
    }

    fn fallback(&self) -> Option<Arc<dyn Launcher>> {
        let script = Arc::clone(&self.then);
        let then: Arc<dyn Launcher> = script;
        Some(then)
    }
}

fn helper(outcome: Outcome) -> Arc<Script> {
    let step = StepId::new(1);
    let events: String = [
        Event::Accepted,
        Event::Started { step },
        Event::Output {
            step,
            data: "keyring refreshed\n".to_owned(),
        },
        Event::Finished { step, outcome },
        Event::Done,
    ]
    .iter()
    .map(|event| encode(event).unwrap())
    .collect();

    Arc::new(Script(format!("read request; printf '%s' '{events}'")))
}

fn plan() -> Plan {
    Plan::root(RootAction::RefreshKeyring)
}

fn run(plan: Plan, yes: bool, prompt: &mut Answers, outcome: Outcome) -> (Exit, String) {
    run_with(helper(outcome), plan, yes, prompt)
}

fn run_with(
    launcher: Arc<dyn Launcher>,
    plan: Plan,
    yes: bool,
    prompt: &mut Answers,
) -> (Exit, String) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut out = Vec::new();
    let exit = carry_out(
        plan,
        Confirm {
            yes,
            dry_run: false,
            json: false,
        },
        None,
        runtime.handle(),
        launcher,
        prompt,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    (exit, String::from_utf8(out).unwrap())
}

fn terminal(answers: &[&'static str]) -> Answers {
    Answers {
        terminal: true,
        answers: answers.iter().copied().collect(),
    }
}

fn without_terminal() -> Answers {
    Answers {
        terminal: false,
        answers: VecDeque::new(),
    }
}

#[test]
fn the_plan_is_shown_then_carried_out_with_its_output() {
    let (exit, out) = run(plan(), true, &mut terminal(&[]), Outcome::Succeeded);

    assert_eq!(exit, Exit::Success);
    assert!(
        out.starts_with("◆ Plan · 1 step\n└─ Refresh the keyring\n   pacman-key"),
        "{out}"
    );
    assert!(
        out.contains("\n● Refresh the keyring\n│  keyring refreshed\n✓ Refresh"),
        "{out}"
    );
    assert!(out.contains("keyring refreshed"), "{out}");
}

#[test]
fn a_no_changes_nothing() {
    let (exit, out) = run(plan(), false, &mut terminal(&["n"]), Outcome::Succeeded);

    assert_eq!(exit, Exit::Declined);
    assert!(!out.contains("keyring refreshed"), "{out}");
}

#[test]
fn without_a_terminal_it_wants_yes() {
    let (exit, _) = run(plan(), false, &mut without_terminal(), Outcome::Succeeded);

    assert_eq!(exit, Exit::NeedsYes);
}

#[test]
fn a_failed_step_fails_the_command() {
    let (exit, _) = run(
        plan(),
        true,
        &mut terminal(&[]),
        Outcome::Failed {
            cause: Failure::ExitCode { code: 1_i32 },
            cleanup_failed: Vec::new(),
        },
    );

    assert_eq!(exit, Exit::Failure);
}

#[test]
fn an_empty_plan_has_nothing_to_ask() {
    let (exit, out) = run(Plan::new([]), false, &mut terminal(&[]), Outcome::Succeeded);

    assert_eq!(exit, Exit::Success);
    assert_eq!(out, "Nothing to do\n");
}

fn through(words: &'static str, prompt: &mut Answers) -> (Exit, String) {
    let launcher = Arc::new(Refusing {
        words,
        then: helper(Outcome::Succeeded),
    });

    run_with(launcher, plan(), true, prompt)
}

#[test]
fn without_a_polkit_agent_a_terminal_asks_through_sudo() {
    let (exit, out) = through(
        "Error executing command as another user: No authentication agent found.",
        &mut terminal(&[]),
    );

    assert_eq!(exit, Exit::Success, "{out}");
    assert!(
        out.contains("\nwarning: pkexec is not available, asking through sudo\n"),
        "{out}"
    );
    assert!(out.contains("keyring refreshed"), "{out}");
    assert!(!out.contains("not carried out"), "{out}");
}

#[test]
fn a_pkexec_that_cannot_run_falls_back_to_sudo() {
    let (exit, out) = through("pkexec must be setuid root", &mut terminal(&[]));

    assert_eq!(exit, Exit::Success, "{out}");
    assert!(out.contains("asking through sudo"), "{out}");
}

#[test]
fn a_denied_password_is_never_asked_again_through_sudo() {
    let (exit, out) = through(
        "Error executing command as another user: Not authorized",
        &mut terminal(&[]),
    );

    assert_eq!(exit, Exit::Refused, "{out}");
    assert!(!out.contains("sudo"), "{out}");
}

#[test]
fn without_a_terminal_sudo_is_never_asked() {
    let (exit, out) = through(
        "Error executing command as another user: No authentication agent found.",
        &mut without_terminal(),
    );

    assert_ne!(exit, Exit::Success, "{out}");
    assert!(!out.contains("sudo"), "{out}");
}

#[test]
fn a_dry_run_prints_the_plan_and_never_asks_or_runs() {
    let mut piped = without_terminal();

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut out = Vec::new();
    let confirm = Confirm {
        yes: false,
        dry_run: true,
        json: false,
    };

    let exit = carry_out(
        plan(),
        confirm,
        Some("alice"),
        runtime.handle(),
        helper(Outcome::Succeeded),
        &mut piped,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    let out = String::from_utf8(out).unwrap();

    assert_eq!(exit, Exit::Success, "{out}");
    assert!(
        out.starts_with("◆ Plan · 1 step\n└─ Refresh the keyring\n   pacman-key"),
        "{out}"
    );
    assert!(
        out.ends_with("\nhint: run it without --dry-run to carry it out\n"),
        "{out}"
    );
    assert!(!out.contains("●"), "{out}");
}

#[test]
fn a_split_plan_is_never_retried_through_sudo() {
    let build = toolbox_plan::BuildRun::new("1").unwrap();
    let packages =
        toolbox_plan::TargetList::new([toolbox_plan::PackageName::new("octopi-git").unwrap()])
            .unwrap();

    let split = Plan::new([toolbox_plan::PlannedAction::Root(
        RootAction::InstallBuilt {
            run: build,
            packages,
            reason: toolbox_plan::InstallReason::Explicit,
        },
    )]);

    let launcher = Arc::new(Refusing {
        words: "pkexec must be setuid root",
        then: helper(Outcome::Succeeded),
    });

    let (exit, out) = run_with(launcher, split, true, &mut terminal(&[]));

    assert_ne!(exit, Exit::Success, "{out}");
    assert!(!out.contains(crate::root::SUDO_NOTE), "{out}");
}

/// `--yes` is for a script, which cannot answer garuda-update either.
#[test]
fn yes_plans_the_upgrade_without_garuda_updates_question() {
    let upgrade = || {
        Plan::root(RootAction::UpgradeSystem {
            upgrader: Upgrader::GarudaUpdate,
        })
    };

    let (_, unattended) = run(upgrade(), true, &mut without_terminal(), Outcome::Succeeded);
    let (_, asked) = run(upgrade(), false, &mut terminal(&["y"]), Outcome::Succeeded);

    assert!(
        unattended.contains("garuda-update --skip-mirrorlist --noconfirm"),
        "{unattended}"
    );
    assert!(!asked.contains("--noconfirm"), "{asked}");
}

/// The keyring repair runs a full upgrade through garuda-update, whose
/// "Proceed with installation?" a script cannot answer.
#[test]
fn yes_lets_garuda_update_answer_inside_a_repair_and_a_terminal_still_asks() {
    let keyring = || {
        Plan::root(RootAction::GarudaUpdateRemote {
            action: RemoteAction::Keyring,
            questions: Questions::Asked,
        })
    };

    let (_, unattended) = run(keyring(), true, &mut without_terminal(), Outcome::Succeeded);
    let (_, asked) = run(keyring(), false, &mut terminal(&["y"]), Outcome::Succeeded);

    assert!(
        unattended.contains("PACMAN_NOCONFIRM=1 garuda-update remote keyring"),
        "{unattended}"
    );
    assert!(!asked.contains("PACMAN_NOCONFIRM"), "{asked}");
}

/// paru's questions would wait for an answer that never comes.
#[test]
fn a_step_that_asks_is_refused_without_a_terminal() {
    let aur = || Plan::user(UserAction::UpgradeAur);

    let (exit, out) = run(aur(), true, &mut without_terminal(), Outcome::Succeeded);

    assert_eq!(exit, Exit::NeedsYes);
    assert!(
        !out.contains("a step asks questions while it runs"),
        "{out}"
    );
    assert!(!out.contains("Done"), "{out}");

    let (answered, _) = run(aur(), true, &mut terminal(&[]), Outcome::Succeeded);
    assert_eq!(answered, Exit::Success);
}

/// The repair scripts garuda-update fetches ask "Are you sure?" themselves,
/// all but the keyring one.
#[test]
fn a_remote_repair_that_asks_is_refused_without_a_terminal() {
    let repair = |action| {
        Plan::root(RootAction::GarudaUpdateRemote {
            action,
            questions: Questions::Asked,
        })
    };

    for &action in RemoteAction::VARIANTS {
        let (exit, out) = run(
            repair(action),
            true,
            &mut without_terminal(),
            Outcome::Succeeded,
        );

        let expected = if action == RemoteAction::Keyring {
            Exit::Success
        } else {
            Exit::NeedsYes
        };

        assert_eq!(exit, expected, "{action:?}: {out}");
    }
}

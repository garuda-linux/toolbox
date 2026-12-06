use std::collections::VecDeque;
use std::sync::Arc;

use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{Plan, UserAction};
use toolbox_services::apply::Launcher;

use super::{Answers, Refusing, helper, plan};
use crate::act::tests::under_json;
use crate::apply::carry_out;
use crate::out::kept_errors;

fn json(yes: bool, dry_run: bool) -> Confirm {
    Confirm {
        yes,
        dry_run,
        json: true,
    }
}

fn carried(plan: Plan, confirm: Confirm, launcher: Arc<dyn Launcher>) -> (Exit, Vec<String>) {
    let (exit, lines, _) = carried_kept(plan, confirm, launcher);
    (exit, lines)
}

/// [`carried`] with the errors kept for standard error.
fn carried_kept(
    plan: Plan,
    confirm: Confirm,
    launcher: Arc<dyn Launcher>,
) -> (Exit, Vec<String>, String) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut terminal = Answers {
        terminal: true,
        answers: VecDeque::new(),
    };

    let (exit, text, kept) = under_json(|out| {
        carry_out(
            plan,
            confirm,
            None,
            runtime.handle(),
            launcher,
            &mut terminal,
            out,
        )
    });

    let lines = text.lines().map(str::to_owned).collect();
    (exit, lines, kept_errors(&kept, exit))
}

/// Each line is one JSON object, and its `event` field.
fn events(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            let value: serde_json::Value = serde_json::from_str(line).unwrap();
            value["event"].as_str().unwrap().to_owned()
        })
        .collect()
}

#[test]
fn a_run_is_json_lines_and_nothing_else() {
    let (exit, lines) = carried(plan(), json(true, false), helper(Outcome::Succeeded));

    assert_eq!(exit, Exit::Success, "{lines:?}");
    assert_eq!(
        events(&lines),
        ["plan", "started", "output", "finished", "done"],
        "{lines:?}"
    );

    // The stand-in helper numbers its step 0, so only the line is checked.
    assert!(
        lines[2].ends_with(r#","line":"keyring refreshed"}"#),
        "{lines:?}"
    );
    assert_eq!(lines[4], r#"{"schema":1,"event":"done","ok":true}"#);
}

#[test]
fn a_failed_step_ends_with_an_error_and_done_not_ok() {
    let failed = Outcome::Failed {
        cause: toolbox_plan::protocol::Failure::ExitCode { code: 1_i32 },
        cleanup_failed: Vec::new(),
    };

    let (exit, lines) = carried(plan(), json(true, false), helper(failed));

    assert_eq!(exit, Exit::Failure, "{lines:?}");
    assert!(lines[3].contains(r#""outcome":"failed""#), "{lines:?}");
    assert_eq!(
        lines[lines.len() - 2..],
        [
            r#"{"schema":1,"event":"error","message":"the change did not finish"}"#,
            r#"{"schema":1,"event":"done","ok":false}"#
        ]
    );
}

#[test]
fn json_without_yes_or_dry_run_prints_nothing_and_wants_yes() {
    let (exit, lines) = carried(plan(), json(false, false), helper(Outcome::Succeeded));

    assert_eq!(exit, Exit::NeedsYes);
    assert!(lines.is_empty(), "{lines:?}");
}

#[test]
fn a_dry_run_is_the_plan_line_alone() {
    let (exit, lines) = carried(plan(), json(false, true), helper(Outcome::Succeeded));

    assert_eq!(exit, Exit::Success);
    assert_eq!(events(&lines), ["plan"], "{lines:?}");
}

#[test]
fn an_empty_plan_is_planned_and_done() {
    let (exit, lines) = carried(Plan::new([]), json(true, false), helper(Outcome::Succeeded));

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        lines,
        [
            r#"{"schema":1,"event":"plan","steps":[]}"#,
            r#"{"schema":1,"event":"done","ok":true}"#
        ]
    );
}

#[test]
fn a_step_that_asks_while_it_runs_is_refused() {
    let aur = Plan::user(UserAction::UpgradeAur);
    let (exit, lines, errors) =
        carried_kept(aur.clone(), json(true, false), helper(Outcome::Succeeded));

    assert_eq!(exit, Exit::NeedsYes);
    assert_eq!(lines, Vec::<String>::new(), "nothing ran, so no event");
    assert!(
        errors.contains(r#""message":"a step asks questions while it runs""#),
        "{errors}"
    );

    let (planned, plan_lines) = carried(aur, json(false, true), helper(Outcome::Succeeded));
    assert_eq!(planned, Exit::Success);
    assert_eq!(events(&plan_lines), ["plan"], "{plan_lines:?}");
}

#[test]
fn the_sudo_note_is_a_warning_line_of_the_stream() {
    let launcher = Arc::new(Refusing {
        words: "Error executing command as another user: No authentication agent found.",
        then: helper(Outcome::Succeeded),
    });

    let (exit, lines) = carried(plan(), json(true, false), launcher);

    assert_eq!(exit, Exit::Success, "{lines:?}");
    assert_eq!(
        events(&lines),
        ["plan", "warning", "started", "output", "finished", "done"],
        "{lines:?}"
    );
}

fn review_plan() -> Plan {
    let bases =
        toolbox_plan::TargetList::new([toolbox_plan::PackageName::new("octopi-git").unwrap()])
            .unwrap();

    Plan::new([toolbox_plan::PlannedAction::User(UserAction::ReviewAur {
        bases,
    })])
}

#[test]
fn a_review_is_refused_under_json_before_any_step_runs() {
    let (exit, lines, errors) =
        carried_kept(review_plan(), json(true, false), helper(Outcome::Succeeded));

    assert_eq!(exit, Exit::NeedsYes, "{lines:?}");
    assert!(errors.contains("asks questions"), "{errors}");
    assert_eq!(lines, Vec::<String>::new());
}

/// Standard output stays empty, so the refusal is the object a usage error
/// under `--json` is, on standard error.
#[test]
fn json_without_yes_is_refused_with_an_error_object() {
    let shown = crate::apply::planned::cannot_ask_object();
    let parsed: serde_json::Value = serde_json::from_str(&shown).unwrap();

    assert_eq!(parsed["schema"], 1_u64);
    assert_eq!(
        parsed["error"]["message"],
        "--json cannot ask before a change"
    );
    assert_eq!(
        parsed["error"]["hint"],
        "pass --yes to carry it out, or --dry-run to see the plan"
    );
    assert_eq!(parsed["error"]["code"], 4_u64);
    assert_eq!(parsed["error"]["reason"], "needs-yes");
    assert!(
        shown.ends_with("}\n") && shown.matches('\n').count() == 1,
        "{shown}"
    );
}

mod selection;
mod size;
mod steps;

use toolbox_core::features::console::ending::Ending;
use toolbox_core::features::console::run::RunName;
use toolbox_core::features::console::{REVIEW_HISTORY_LINES, StepKind};
use toolbox_plan::protocol::{Event, Failure, Mode, Outcome};
use toolbox_plan::{Area, StepId};
use toolbox_system::pkexec::Refusal;

use super::{Console, ConsoleRefusal, Status, StepState};
use crate::apply::{HelperFault, Listed, PlanId, Problem, Report};

/// The plan the tests run, and one sent while it runs.
const FIRST: PlanId = PlanId::new(1);
const SECOND: PlanId = PlanId::new(2);

const fn finished(succeeded: bool) -> Report {
    Report::PlanFinished { succeeded }
}

fn listed(number: u32, command: &str, kind: StepKind) -> Listed {
    Listed {
        id: StepId::new(number),
        commands: vec![command.to_owned()],
        kind,
        label: "",
        area: Area::Packages,
    }
}

fn started(console: &mut Console) {
    console.take(Report::PlanStarted {
        plan: FIRST,
        steps: vec![
            listed(1, "pacman -S firefox", StepKind::Plain),
            listed(2, "systemctl enable sshd", StepKind::Plain),
        ],
    });
}

fn states(console: &Console) -> Vec<StepState> {
    console.steps().iter().map(|step| step.state).collect()
}

#[test]
fn a_new_console_is_idle_and_empty() {
    let console = Console::new();

    assert_eq!(console.status(), Status::Idle);
    assert_eq!(console.steps(), []);
}

#[test]
fn a_step_the_run_never_came_to_is_told_as_not_run() {
    let mut console = Console::new();
    started(&mut console);
    console.take(Report::Step(Event::Started {
        step: StepId::new(1),
    }));
    let cause = Failure::ExitCode { code: 1_i32 };
    console.take(Report::Step(Event::Finished {
        step: StepId::new(1),
        outcome: Outcome::Failed {
            cause,
            cleanup_failed: Vec::new(),
        },
    }));
    console.take(finished(false));

    assert_eq!(
        states(&console),
        [StepState::Failed(cause), StepState::NotRun]
    );
}

#[test]
fn a_step_cancelled_before_it_started_did_not_run() {
    let mut console = Console::new();
    started(&mut console);
    for step in [1_u32, 2] {
        console.take(Report::Step(Event::Finished {
            step: StepId::new(step),
            outcome: Outcome::Cancelled,
        }));
    }

    assert_eq!(states(&console), [StepState::NotRun, StepState::NotRun]);
}

#[test]
fn a_started_plan_lists_its_steps_waiting() {
    let mut console = Console::new();
    started(&mut console);

    assert_eq!(console.status(), Status::Running);
    assert_eq!(states(&console), [StepState::Waiting, StepState::Waiting]);
    assert_eq!(console.steps()[1].command, "systemctl enable sshd");
}

#[test]
fn step_events_move_each_step_along() {
    let mut console = Console::new();
    started(&mut console);

    console.take(Report::Step(Event::Started {
        step: StepId::new(1),
    }));
    assert_eq!(states(&console), [StepState::Running, StepState::Waiting]);

    console.take(Report::Step(Event::Finished {
        step: StepId::new(1),
        outcome: Outcome::Succeeded,
    }));
    console.take(Report::Step(Event::Finished {
        step: StepId::new(2),
        outcome: Outcome::Failed {
            cause: Failure::ExitCode { code: 3_i32 },
            cleanup_failed: Vec::new(),
        },
    }));

    assert_eq!(
        states(&console),
        [
            StepState::Succeeded,
            StepState::Failed(Failure::ExitCode { code: 3_i32 })
        ]
    );
}

#[test]
fn output_reaches_the_terminal() {
    let mut console = Console::new();
    started(&mut console);

    console.take(Report::Step(Event::Output {
        step: StepId::new(1),
        data: "resolving dependencies...\r\n".to_owned(),
    }));

    assert!(console.output_text().contains("resolving dependencies"));
}

#[test]
fn the_end_of_the_plan_sets_its_result() {
    let mut console = Console::new();
    started(&mut console);

    console.take(finished(true));

    assert_eq!(console.status(), Status::Succeeded);
}

#[test]
fn a_refused_second_plan_does_not_overwrite_the_running_one() {
    let mut console = Console::new();
    started(&mut console);

    console.take(Report::Busy { plan: SECOND });
    assert_eq!(console.refusal(), Some(ConsoleRefusal::Busy));
    assert!(console.running());
    assert_eq!(console.status(), Status::Running);

    console.take(finished(true));
    assert_eq!(console.status(), Status::Succeeded);
}

#[test]
fn each_sent_plan_gets_a_new_id() {
    let mut console = Console::new();
    let plan = toolbox_plan::Plan::root(toolbox_plan::RootAction::RefreshKeyring);

    let first = console.plan_sent(&plan, RunName::Changes);
    console.clear_output();
    let second = console.plan_sent(&plan, RunName::Changes);

    assert_ne!(first, second, "clearing keeps the count");
}

#[test]
fn a_plan_runs_from_its_start_to_its_end() {
    let mut console = Console::new();
    assert!(!console.running());

    started(&mut console);
    assert!(console.running());

    console.take(finished(false));
    assert!(!console.running());
}

#[test]
fn the_refusal_notice_ends_with_the_run_it_waits_for() {
    let mut console = Console::new();
    started(&mut console);
    console.take(Report::Busy { plan: SECOND });

    console.take(finished(true));

    assert_eq!(console.refusal(), None);
    assert!(!console.running());

    console.take(Report::Busy { plan: SECOND });
    console.take(Report::OthersEnded);
    assert_eq!(console.refusal(), None);
}

#[test]
fn problems_and_the_helpers_reason_are_kept_for_showing() {
    let mut console = Console::new();
    started(&mut console);

    console.take(Report::Step(Event::Rejected {
        reason: "unknown package".to_owned(),
    }));
    console.take(Report::Problem(Problem::Refused(Refusal::Dismissed)));

    assert_eq!(console.rejected(), Some("unknown package"));
    assert_eq!(
        console.problem(),
        Some(&Problem::Refused(Refusal::Dismissed))
    );
}

#[test]
fn a_new_plan_clears_the_last_ones_problem_and_notices() {
    let mut console = Console::new();
    started(&mut console);
    console.take(Report::Problem(Problem::HelperFailed(HelperFault::Ended(
        String::new(),
    ))));
    console.take(Report::CancelWaits);
    console.take(finished(false));

    started(&mut console);

    assert_eq!(console.problem(), None);
    assert!(!console.cancel_waits());
    assert_eq!(console.status(), Status::Running);
}

#[test]
fn a_stop_shows_until_the_run_ends() {
    let mut console = Console::new();
    console.ask_stop();
    assert!(!console.stopping(), "nothing runs");

    started(&mut console);
    console.ask_stop();
    assert!(console.stopping());
    assert!(!console.cancel_waits());

    console.take(finished(false));
    assert!(!console.stopping());
}

#[test]
fn the_ending_counts_the_steps_that_had_nothing_to_do() {
    let mut console = Console::new();
    started(&mut console);
    for (step, outcome) in [(1, Outcome::Succeeded), (2, Outcome::Skipped)] {
        console.take(Report::Step(Event::Finished {
            step: StepId::new(step),
            outcome,
        }));
    }

    console.take(finished(true));

    assert_eq!(console.ending(Mode::Run), Ending::Partly { skipped: 1 });
    assert_eq!(console.ending(Mode::DryRun), Ending::Tested);
}

fn output(console: &mut Console, data: &str) {
    console.take(Report::Step(Event::Output {
        step: StepId::new(1),
        data: data.to_owned(),
    }));
}

/// A plan of the one step `command` of `kind`, which runs.
fn running(command: &str, kind: StepKind) -> Console {
    let mut console = Console::new();
    console.take(Report::PlanStarted {
        plan: FIRST,
        steps: vec![listed(1, command, kind)],
    });
    console.take(Report::Step(Event::Started {
        step: StepId::new(1),
    }));
    console
}

#[test]
fn a_review_keeps_its_start_and_says_when_it_is_cut_all_the_same() {
    let lines = |count: usize| format!("PKGBUILD\r\n{}", "x\r\n".repeat(count));

    let mut other = running("pacman -S firefox", StepKind::Plain);
    output(&mut other, &lines(6000));
    assert!(!other.output_text().starts_with("PKGBUILD"));
    assert!(!other.review_cut());

    let mut console = running("paru -G -- octopi-git", StepKind::Review);
    output(&mut console, &lines(6000));
    assert!(console.output_text().starts_with("PKGBUILD"));
    assert!(!console.review_cut());

    output(&mut console, &lines(REVIEW_HISTORY_LINES));
    assert!(console.review_cut());
}

#[test]
fn copied_and_shared_output_holds_no_hidden_character_but_the_joiner() {
    let mut console = running("makepkg", StepKind::Plain);
    output(
        &mut console,
        "evil\u{202e}txt.exe a\u{200b}b \u{1f468}\u{200d}\u{1f469}\r\n",
    );

    let text = console.output_text();
    assert!(text.contains("\u{1f468}\u{200d}\u{1f469}"), "{text:?}");
    assert!(!text.contains(['\u{202e}', '\u{200b}']), "{text:?}");
    assert_eq!(console.shareable_output().text(), text);
}

#[test]
fn the_output_counts_once_a_program_wrote_and_clears_only_after_the_plan() {
    let mut console = Console::new();
    started(&mut console);

    assert!(!console.has_output());
    output(&mut console, "resolving dependencies...\r\n");
    assert!(console.has_output());
    assert_eq!(console.output_text(), "resolving dependencies...");
    console.clear_output();
    assert!(console.has_output(), "the running plan's output went");

    console.take(finished(true));

    console.clear_output();
    assert!(!console.has_output());
    assert_eq!(console.output_text(), "");
    assert_eq!(console.steps(), []);
    assert_eq!(console.status(), Status::Idle);
}

#[test]
fn clearing_the_output_hides_the_last_share_link_too() {
    let mut console = Console::new();
    started(&mut console);
    output(&mut console, "done\r\n");
    console.take(finished(true));
    *console.share_mut() = toolbox_services::share::Upload::Done(toolbox_privatebin::Paste {
        link: "https://bin.example/?a#key".to_owned(),
        delete_link: String::new(),
    });

    console.clear_output();

    assert_eq!(console.share(), &toolbox_services::share::Upload::Idle);
}

#[test]
fn a_new_plan_starts_with_an_empty_terminal() {
    let mut console = Console::new();
    started(&mut console);
    output(&mut console, "old run\r\n");
    console.take(finished(true));

    started(&mut console);

    assert!(!console.has_output());
    assert_eq!(console.output_text(), "");
}

#[test]
fn a_new_plan_hides_the_last_share_link() {
    let mut console = Console::new();
    started(&mut console);
    console.take(finished(true));
    *console.share_mut() = toolbox_services::share::Upload::Done(toolbox_privatebin::Paste {
        link: "https://bin.example/?a#key".to_owned(),
        delete_link: String::new(),
    });

    started(&mut console);

    assert_eq!(console.share(), &toolbox_services::share::Upload::Idle);
}

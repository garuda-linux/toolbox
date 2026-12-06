mod failed;
mod stopped;
mod width;

use core::cell::Cell;
use core::time::Duration;
use std::time::Instant;

use toolbox_cli::output::{Glyphs, Paint, Style};
use toolbox_core::features::console::StepKind;
use toolbox_plan::protocol::{Event, Failure, Mode, Outcome};
use toolbox_plan::{Area, StepId};
use toolbox_services::apply::{HelperFault, Listed, PlanId, Problem, Report};
use toolbox_system::pkexec::Refusal;

use super::{Clock, Show};

const PLAN: PlanId = PlanId::new(1);
const FIRST: StepId = StepId::new(0);
const SECOND: StepId = StepId::new(1);
const PLAIN: Paint = Paint::new(Style::Plain);

fn listed(id: StepId, label: &'static str) -> Listed {
    Listed {
        id,
        commands: vec!["pacman-key --refresh-keys".to_owned()],
        kind: StepKind::Plain,
        label,
        area: Area::UpdateRepair,
    }
}

fn ticking(tick: Duration) -> Clock {
    let start = Instant::now();
    let reads = Cell::new(0_u32);

    Box::new(move || {
        let read = reads.get();
        reads.set(read + 1);
        start + tick * read
    })
}

fn run_in(paint: Paint, mode: Mode) -> Show {
    Show::new(paint, mode, ticking(Duration::from_millis(4_200)))
}

fn plain_run() -> Show {
    run_in(PLAIN, Mode::Run)
}

fn shown(show: &mut Show, reports: &[Report]) -> String {
    reports.iter().map(|report| show.report(report)).collect()
}

/// What standard output and standard error get.
fn split(show: &mut Show, reports: &[Report]) -> (String, String) {
    let (mut out, mut errors) = (String::new(), String::new());
    for report in reports {
        out.push_str(&show.report(report));
        errors.push_str(&show.take_errors());
    }

    (out, errors)
}

fn started() -> Report {
    Report::PlanStarted {
        plan: PLAN,
        steps: vec![listed(FIRST, "Refresh the keyring")],
    }
}

fn two_started() -> Report {
    Report::PlanStarted {
        plan: PLAN,
        steps: vec![
            listed(FIRST, "Refresh the keyring"),
            listed(SECOND, "Update the system"),
        ],
    }
}

const fn begun(step: StepId) -> Report {
    Report::Step(Event::Started { step })
}

const fn ended(step: StepId, outcome: Outcome) -> Report {
    Report::Step(Event::Finished { step, outcome })
}

fn finished(outcome: Outcome) -> Report {
    ended(FIRST, outcome)
}

const fn plan_finished(succeeded: bool) -> Report {
    Report::PlanFinished {
        plan: PLAN,
        succeeded,
    }
}

fn output(data: &str) -> Report {
    Report::Step(Event::Output {
        step: FIRST,
        data: data.to_owned(),
    })
}

const fn exit_code_one() -> Outcome {
    Outcome::Failed {
        cause: Failure::ExitCode { code: 1_i32 },
        cleanup_failed: Vec::new(),
    }
}

#[test]
fn each_step_counts_up_with_its_output_in_the_gutter() {
    let text = shown(
        &mut plain_run(),
        &[
            two_started(),
            begun(FIRST),
            output("line one\nline two\n"),
            ended(FIRST, Outcome::Succeeded),
            begun(SECOND),
            ended(SECOND, Outcome::Succeeded),
            plan_finished(true),
        ],
    );

    assert_eq!(
        text,
        "\n● Refresh the keyring  1/2\n\
         │  line one\n\
         │  line two\n\
         ✓ Refresh the keyring  4.2s\n\
         ● Update the system  2/2\n\
         ✓ Update the system  4.2s\n\
         \n◆ Done · 2 steps in 21.0s\n"
    );
}

#[test]
fn a_single_step_has_no_counter() {
    let text = shown(
        &mut plain_run(),
        &[
            started(),
            begun(FIRST),
            finished(Outcome::Succeeded),
            plan_finished(true),
        ],
    );

    assert_eq!(
        text,
        "\n● Refresh the keyring\n✓ Refresh the keyring  4.2s\n\n◆ Done · 1 step in 12.6s\n"
    );
}

#[test]
fn the_time_of_a_step_ends_at_the_terminal_s_edge() {
    let mut show = plain_run().width(Some(30));
    let wide = shown(
        &mut show,
        &[started(), begun(FIRST), finished(Outcome::Succeeded)],
    );

    assert_eq!(wide.lines().last(), Some("✓ Refresh the keyring     4.2s"));
    assert_eq!(
        wide.lines().last().map(str::chars).map(Iterator::count),
        Some(30)
    );

    show.resize(10);
    let narrow = shown(&mut show, &[begun(FIRST), finished(Outcome::Succeeded)]);
    assert_eq!(
        narrow.lines().last(),
        Some("✓ Refresh the keyring  4.2s"),
        "a narrow terminal keeps two spaces"
    );
}

#[test]
fn a_failed_step_is_named_under_the_closing_line() {
    let (out, errors) = split(
        &mut plain_run(),
        &[
            started(),
            begun(FIRST),
            finished(exit_code_one()),
            plan_finished(false),
        ],
    );

    assert_eq!(
        out,
        "\n● Refresh the keyring\n✗ Refresh the keyring failed  4.2s\n\n◆ Not finished · 0 of 1 step\n"
    );
    assert_eq!(
        errors,
        "error: Refresh the keyring failed with exit code 1\nhint: the step's last lines above say why\n"
    );
}

#[test]
fn a_helper_that_cannot_start_says_so_once() {
    let (out, errors) = split(
        &mut plain_run(),
        &[
            started(),
            begun(FIRST),
            Report::Problem(Problem::HelperFailed(HelperFault::Start(
                "/usr/bin/systemctl: no such file".to_owned(),
            ))),
            plan_finished(false),
        ],
    );

    assert_eq!(
        out,
        "\n● Refresh the keyring\n\n◆ Not finished · 0 of 1 step\n"
    );
    assert_eq!(
        errors,
        "error: the helper did not start\nhint: add --verbose to see the program's own words\n"
    );
}

#[test]
fn a_test_run_tells_that_nothing_changed() {
    let text = shown(
        &mut run_in(PLAIN, Mode::DryRun),
        &[started(), finished(Outcome::Skipped), plan_finished(true)],
    );

    assert_eq!(
        text,
        "\n○ Refresh the keyring  skipped\n\n◆ Test mode, nothing was changed · 1 step in 4.2s\n"
    );
}

#[test]
fn a_coloured_run_paints_its_signs() {
    let text = shown(
        &mut run_in(Paint::new(Style::Color), Mode::Run),
        &[
            two_started(),
            begun(FIRST),
            ended(FIRST, Outcome::Succeeded),
            begun(SECOND),
            ended(SECOND, exit_code_one()),
        ],
    );

    assert!(
        text.starts_with("\n\u{1b}[36m●\u{1b}[0m Refresh the keyring  \u{1b}[2m1/2\u{1b}[0m\n"),
        "{text:?}"
    );
    assert!(
        text.contains("\u{1b}[32m✓\u{1b}[0m Refresh the keyring  \u{1b}[2m4.2s\u{1b}[0m\n"),
        "{text:?}"
    );
    assert!(
        text.contains("\u{1b}[31m✗\u{1b}[0m Update the system failed  \u{1b}[2m4.2s\u{1b}[0m\n"),
        "{text:?}"
    );
}

#[test]
fn a_refusal_says_what_helps_on_a_hint_line() {
    let (out, errors) = split(
        &mut plain_run(),
        &[
            started(),
            Report::Problem(Problem::Refused(Refusal::Dismissed)),
            plan_finished(false),
        ],
    );

    assert_eq!(out, "\n◆ Not finished · 0 of 1 step\n");
    assert_eq!(
        errors,
        "error: not carried out: the password dialog was closed\nhint: run it again and enter your password\n"
    );
}

/// Work before the plan, such as ranking mirrors, counts in the closing
/// time, not only the steps.
#[test]
fn the_closing_time_counts_the_work_before_the_plan() {
    let mut show = plain_run().prepared(Duration::from_secs(120));
    let text = shown(
        &mut show,
        &[
            started(),
            begun(FIRST),
            finished(Outcome::Succeeded),
            plan_finished(true),
        ],
    );

    assert!(text.ends_with("\n◆ Done · 1 step in 2m 13s\n"), "{text}");
}

#[test]
fn plain_output_keeps_the_last_redraw_of_each_line_without_escapes() {
    let text = shown(
        &mut plain_run().plain(true),
        &[
            started(),
            begun(FIRST),
            output("\u{1b}[?25l\u{1b}[1F core  0%\r core 5"),
            output("0%\r core 100%\r\n\u{1b}[1;31merror: \u{1b}[0mno"),
            finished(Outcome::Succeeded),
        ],
    );

    assert_eq!(
        text,
        "\n● Refresh the keyring\n│   core 100%\n│  error: no\n✓ Refresh the keyring  4.2s\n"
    );
}

/// A terminal gets the output as it comes, the gutter drawn again after
/// each `\r`, so a bar redraws behind it.
#[test]
fn a_terminal_gets_each_redraw_behind_the_gutter() {
    let text = shown(
        &mut plain_run(),
        &[
            started(),
            begun(FIRST),
            output(" core  0%\r core 50%\r core 100%\r\n"),
        ],
    );

    assert!(
        text.ends_with("│   core  0%\r│   core 50%\r│   core 100%\r\n"),
        "{text:?}"
    );
}

/// The helper died mid-step, so the step never finished. Its last line
/// still shows, before the error.
#[test]
fn the_last_line_of_a_step_the_helper_left_shows_in_plain_output() {
    let mut show = plain_run().plain(true);
    let text = shown(
        &mut show,
        &[
            started(),
            begun(FIRST),
            output("==> Building image"),
            Report::Problem(Problem::HelperFailed(HelperFault::Ended(String::new()))),
        ],
    );

    assert!(
        text.ends_with("● Refresh the keyring\n│  ==> Building image\n"),
        "{text}"
    );
    assert_eq!(show.take_errors(), "", "held for the closing line");
    assert_eq!(show.end(), "");
    assert!(show.take_errors().starts_with("error: the helper"));
}

#[test]
fn a_question_without_its_line_break_shows_once_the_output_rests() {
    let mut show = plain_run().plain(true);

    shown(&mut show, &[started(), begun(FIRST)]);

    assert_eq!(show.report(&output("Proceed? [Y/n] ")), "");
    assert_eq!(show.idle(), "│  Proceed? [Y/n] ");
    assert_eq!(show.report(&output("\r\n")), "\n");
}

#[test]
fn nerd_glyphs_start_a_step_with_its_area_icon() {
    let text = shown(
        &mut run_in(PLAIN.glyphs(Glyphs::Nerd), Mode::Run),
        &[started(), begun(FIRST)],
    );

    assert_eq!(text, "\n\u{f0ad} Refresh the keyring\n");
}

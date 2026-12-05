use core::time::Duration;

use toolbox_cli::output::Style;
use toolbox_plan::StepId;
use toolbox_plan::protocol::{Event, Failure, Mode, Outcome};
use toolbox_services::apply::Report;

use super::super::{Show, Words};
use super::{finished, output, plan_finished, started, ticking};

/// This development host's pacman 7 (in a user namespace, with a scratch
/// database) while its lock file exists, as `script(1)` caught it.
const PACMAN_LOCKED: &str = include_str!("../fixtures/host/pacman-locked.pty");

fn failed_run(words: Words, data: &str) -> String {
    let mut show = Show::new(
        Style::Plain,
        Mode::of_dry_run(false),
        ticking(Duration::from_millis(4_200)),
    )
    .words(words);

    let mut errors = String::new();
    for report in [
        started(),
        Report::Step(Event::Started {
            step: StepId::new(0),
        }),
        output(data),
        finished(Outcome::Failed {
            cause: Failure::ExitCode { code: 1_i32 },
            cleanup_failed: Vec::new(),
        }),
        plan_finished(false),
    ] {
        show.report(&report);
        errors.push_str(&show.take_errors());
    }

    errors
}

#[test]
fn a_failed_step_shows_its_last_lines_under_the_error() {
    assert_eq!(
        failed_run(Words::Hinted, PACMAN_LOCKED),
        "\nerror: the change did not finish\n\
         \x20 error: failed to init transaction (unable to lock database)\n\
         \x20 error: could not lock database: File exists\n\
         \x20   if you're sure a package manager is not already\n\
         \x20   running, you can remove /tmp/pcap/db/db.lck\n"
    );
}

/// Two lines put in front of the capture: only the last five lines show.
#[test]
fn a_failed_step_shows_at_most_five_lines() {
    let errors = failed_run(Words::Hinted, &format!("one\r\ntwo\r\n{PACMAN_LOCKED}"));

    assert!(
        errors.contains("\n  two\n  error: failed to init"),
        "{errors}"
    );
    assert!(!errors.contains("one"), "{errors}");
}

#[test]
fn with_verbose_a_failed_step_adds_nothing_under_the_error() {
    assert_eq!(
        failed_run(Words::Shown, PACMAN_LOCKED),
        "\nerror: the change did not finish\n"
    );
}

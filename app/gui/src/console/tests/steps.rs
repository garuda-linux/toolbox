use toolbox_core::features::console::StepKind;
use toolbox_plan::StepId;
use toolbox_plan::protocol::{Event, Outcome};

use super::{FIRST, listed, started};
use crate::apply::{Listed, Report};
use crate::console::Console;

/// A step of several commands shows where one ends and the next starts.
#[test]
fn the_commands_of_a_step_are_told_apart() {
    let checks = ["check that gtg1 is an ordinary account", "chsh gtg1"];
    let step = Listed {
        commands: checks.map(str::to_owned).to_vec(),
        ..listed(1, "", StepKind::Plain)
    };

    let mut console = Console::new();
    console.take(Report::PlanStarted {
        plan: FIRST,
        steps: vec![step],
    });

    let rows: Vec<&str> = console
        .steps()
        .iter()
        .map(|row| row.command.as_str())
        .collect();

    assert_eq!(rows, ["check that gtg1 is an ordinary account · chsh gtg1"]);
}

/// The helper starts the plan with its next event.
#[test]
fn a_run_waits_for_another_only_until_it_starts() {
    let mut console = Console::new();
    started(&mut console);
    assert!(!console.others_run());

    console.take(Report::Step(Event::OthersRun));
    assert!(console.others_run());

    console.take(Report::Step(Event::Accepted));
    assert!(!console.others_run());
}

/// It would hide what the steps before and after it print.
#[test]
fn a_step_that_ends_on_the_alternate_screen_gives_the_output_back() {
    let step = StepId::new(1);
    let mut console = Console::new();
    started(&mut console);
    console.take(Report::Step(Event::Output {
        step,
        data: "before\x1b[?1049hbody".to_owned(),
    }));

    console.take(Report::Step(Event::Finished {
        step,
        outcome: Outcome::Succeeded,
    }));

    assert_eq!(console.output_text(), "before");
}

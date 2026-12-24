use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::console::StepKind;
use toolbox_plan::protocol::{Event, Failure, Outcome};
use toolbox_plan::{Area, StepId};

use crate::apply::{Listed, PlanId, Report};
use crate::command::{Command, UiCommand, channel};
use crate::console::Console;
use crate::page::PageId;

const OPEN: &str = "Open Maintenance";

/// A console whose one step ended with `outcome`, none while it runs.
fn ended(outcome: Option<Outcome>) -> Console {
    let (plan, step) = (PlanId::new(1), StepId::new(1));
    let mut console = Console::new();
    console.take(Report::PlanStarted {
        plan,
        steps: vec![Listed {
            id: step,
            commands: vec!["pacman -S cowsay".to_owned()],
            kind: StepKind::Plain,
            label: "",
            area: Area::Packages,
        }],
    });
    console.take(Report::Step(Event::Started { step }));

    if let Some(outcome) = outcome {
        let succeeded = outcome == Outcome::Succeeded;
        console.take(Report::Step(Event::Finished { step, outcome }));
        console.take(Report::PlanFinished { succeeded });
    }

    console
}

fn killed() -> Outcome {
    Outcome::Failed {
        cause: Failure::Signal { signal: 3_i32 },
        cleanup_failed: Vec::new(),
    }
}

fn offered(outcome: Option<Outcome>, locked: bool) -> bool {
    let console = ended(outcome);
    let (commands, _receiver) = channel();
    let mut harness = toolbox_gui_kit::testing::harness(700.0, 200.0)
        .build_ui(|ui| super::super::lock::hint(ui, &console, locked, &commands));

    harness.run();
    harness.query_by_label(OPEN).is_some()
}

#[test]
fn a_killed_step_that_left_the_lock_leads_to_maintenance() {
    let console = ended(Some(killed()));
    let (commands, receiver) = channel();
    let mut harness = toolbox_gui_kit::testing::harness(700.0, 200.0)
        .build_ui(|ui| super::super::lock::hint(ui, &console, true, &commands));

    harness.run();
    harness.get_by_label(OPEN).click();
    harness.run();

    let opened = Command::Ui(UiCommand::Navigate(PageId::Maintenance));
    assert!(receiver.drain().map(|sent| sent.command).eq([opened]));
}

#[test]
fn the_lock_is_named_only_where_an_ended_run_left_it() {
    assert!(offered(Some(Outcome::Cancelled), true));
    assert!(!offered(Some(killed()), false), "no lock is there");
    assert!(!offered(Some(Outcome::Succeeded), true), "nothing failed");
    assert!(!offered(None, true), "the lock belongs to the run");
}

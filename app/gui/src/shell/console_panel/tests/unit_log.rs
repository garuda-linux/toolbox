use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::console::StepKind;
use toolbox_core::features::console::run::RunName;
use toolbox_core::features::services::plan_control;
use toolbox_plan::protocol::{Event, Failure, Outcome};
use toolbox_plan::{Area, Plan, UnitName, UnitOperation, UnitScope};

use crate::apply::{Listed, Report};
use crate::command::{Command, ServiceCommand, channel};
use crate::console::Console;

fn ended(operation: UnitOperation, scope: UnitScope, outcome: Outcome) -> Console {
    let unit = UnitName::new("smb.service").unwrap();
    let plan: Plan = plan_control(operation, scope, unit);
    let step = plan.steps()[0].id;
    let mut console = Console::new();
    let id = console.plan_sent(&plan, RunName::of(&plan));
    let succeeded = outcome == Outcome::Succeeded;
    console.take(Report::PlanStarted {
        plan: id,
        steps: vec![Listed {
            id: step,
            commands: vec!["systemctl start smb.service".to_owned()],
            kind: StepKind::Plain,
            label: "",
            area: Area::Services,
        }],
    });

    console.take(Report::Step(Event::Started { step }));
    console.take(Report::Step(Event::Finished { step, outcome }));
    console.take(Report::PlanFinished { succeeded });
    console
}

fn failed() -> Outcome {
    Outcome::Failed {
        cause: Failure::ExitCode { code: 1 },
        cleanup_failed: Vec::new(),
    }
}

fn asked(console: &Console) -> Option<Command> {
    let (commands, receiver) = channel();
    let mut harness = toolbox_gui_kit::testing::harness(700.0, 200.0)
        .build_ui(|ui| super::super::unit_log::offer(ui, console, &commands));

    harness.run();
    harness.query_by_label("Show Logs")?.click();
    harness.run();
    receiver.drain().map(|sent| sent.command).next()
}

#[test]
fn a_service_that_did_not_start_leads_to_its_log() {
    for scope in [UnitScope::System, UnitScope::User] {
        let logs = ServiceCommand::Logs {
            scope,
            unit: UnitName::new("smb.service").unwrap(),
        };

        let console = ended(UnitOperation::Start, scope, failed());
        assert_eq!(asked(&console), Some(Command::from(logs)));
    }
}

#[test]
fn a_good_start_and_a_failed_stop_offer_no_log() {
    let started = ended(UnitOperation::Start, UnitScope::System, Outcome::Succeeded);
    assert_eq!(asked(&started), None);

    let stopped = ended(UnitOperation::Stop, UnitScope::System, failed());
    assert_eq!(asked(&stopped), None);
}

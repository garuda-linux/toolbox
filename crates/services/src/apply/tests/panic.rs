use core::time::Duration;
use std::sync::Arc;

use tokio::process::Command as Process;
use toolbox_plan::protocol::Mode;

use super::root_plan;
use crate::apply::{
    ApplyCommand, ApplyHandle, HelperFault, Launcher, PlanId, Problem, Report, spawn,
};
use crate::waking::Wake;

/// Stands for a bug in the service: it panics when the plan starts.
struct Broken;

impl Launcher for Broken {
    fn command(&self) -> Process {
        Process::new("/nonexistent/garuda-toolbox-helper")
    }

    fn mode(&self) -> Mode {
        panic!("a bug in the apply service");
    }
}

/// The reports of one failed plan: its start, the lost helper, its end.
fn failed_plan(handle: &ApplyHandle) -> Vec<Report> {
    core::iter::repeat_with(|| handle.wait_for(Duration::from_secs(10)).unwrap())
        .take(3)
        .collect()
}

fn fails(reports: &[Report], id: PlanId) -> bool {
    matches!(
        reports,
        [
            Report::PlanStarted { plan, steps: _ },
            Report::Problem(Problem::HelperFailed(HelperFault::Lost(_))),
            Report::PlanFinished {
                plan: finished,
                succeeded: false,
            },
        ] if *plan == id && *finished == id
    )
}

/// The page that sent the plan would wait for its end forever.
#[test]
fn a_plan_whose_run_panics_fails() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let handle = spawn(runtime.handle(), Wake::none(), Arc::new(Broken));
    let plan = PlanId::new(1);

    handle.send(ApplyCommand::Run {
        id: plan,
        plan: root_plan(),
    });
    let reports = failed_plan(&handle);

    assert!(fails(&reports, plan), "{reports:?}");
}

/// The page that sent the later plan would wait for its start forever.
#[test]
fn a_plan_sent_after_the_panic_fails_at_once() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let handle = spawn(runtime.handle(), Wake::none(), Arc::new(Broken));
    handle.send(ApplyCommand::Run {
        id: PlanId::new(1),
        plan: root_plan(),
    });
    failed_plan(&handle);

    let later = PlanId::new(2);
    handle.send(ApplyCommand::Run {
        id: later,
        plan: root_plan(),
    });
    let reports = failed_plan(&handle);

    assert!(fails(&reports, later), "{reports:?}");
}

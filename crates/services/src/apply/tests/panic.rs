use core::time::Duration;
use std::sync::Arc;

use tokio::process::Command as Process;
use toolbox_core::features::console::HelperFailure;
use toolbox_plan::protocol::Mode;

use super::root_plan;
use crate::apply::{ApplyCommand, Launcher, PlanId, Problem, Report, spawn};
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

/// Without a word the window would wait for the plan forever.
#[test]
fn a_panic_of_the_service_is_reported_as_a_lost_helper() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let handle = spawn(runtime.handle(), Wake::none(), Arc::new(Broken));

    handle.send(ApplyCommand::Run {
        id: PlanId::new(1),
        plan: root_plan(),
    });

    let report = handle.wait_for(Duration::from_secs(10)).unwrap();

    assert!(
        matches!(
            report,
            Report::Problem(Problem::HelperFailed {
                kind: HelperFailure::Lost,
                detail: _,
            })
        ),
        "{report:?}"
    );
}

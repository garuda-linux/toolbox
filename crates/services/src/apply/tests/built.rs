use std::sync::Arc;

use parking_lot::Mutex;
use tokio::process::Command as Process;
use toolbox_plan::protocol::{Event, Failure, Mode, Outcome};
use toolbox_plan::{
    BuildRun, InstallReason, PackageName, Plan, PlannedAction, RootAction, StepId, TargetList,
};

use super::super::built::runs;
use super::{FakeLauncher, Launcher, events_script, finished, run};

struct Watched {
    helper: FakeLauncher,
    removed: Arc<Mutex<Vec<BuildRun>>>,
}

impl Launcher for Watched {
    fn command(&self) -> Process {
        self.helper.command()
    }

    fn mode(&self) -> Mode {
        self.helper.mode()
    }

    fn remove_built(&self, runs: &[BuildRun]) {
        self.removed.lock().extend_from_slice(runs);
    }
}

fn build_run() -> BuildRun {
    BuildRun::new("1a2b").unwrap()
}

fn install_of(run: BuildRun) -> RootAction {
    RootAction::InstallBuilt {
        run,
        packages: TargetList::new([PackageName::new("octopi-git").unwrap()]).unwrap(),
        reason: InstallReason::Explicit,
    }
}

/// The runs told to go after the install of a finished package ended so.
async fn removed_after(outcome: Outcome) -> Vec<BuildRun> {
    let succeeded = outcome == Outcome::Succeeded;
    let step = StepId::new(1);
    let removed = Arc::new(Mutex::new(Vec::new()));
    let launcher = Watched {
        helper: FakeLauncher {
            script: events_script(&[
                Event::Accepted,
                Event::Started { step },
                Event::Finished { step, outcome },
                Event::Done,
            ]),
            mode: Mode::Run,
        },
        removed: Arc::clone(&removed),
    };

    let reports = run(Plan::root(install_of(build_run())), launcher).await;
    assert_eq!(reports.last(), Some(&finished(succeeded)));

    removed.lock().clone()
}

#[tokio::test]
async fn a_finished_package_goes_once_it_is_installed() {
    assert_eq!(removed_after(Outcome::Succeeded).await, [build_run()]);
}

/// The old package may be gone by then, so the finished one is kept.
#[tokio::test]
async fn a_finished_package_stays_when_its_install_failed() {
    let failed = Outcome::Failed {
        cause: Failure::ExitCode { code: 1_i32 },
        cleanup_failed: Vec::new(),
    };

    assert_eq!(removed_after(failed).await, []);
}

#[test]
fn a_run_between_the_installs_of_another_one_is_named_once() {
    let other = BuildRun::new("3c4d").unwrap();
    let plan = Plan::new(
        [build_run(), other.clone(), build_run()].map(|run| PlannedAction::Root(install_of(run))),
    );

    assert_eq!(runs(&plan), [build_run(), other]);
}

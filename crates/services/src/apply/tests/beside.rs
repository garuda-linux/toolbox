//! A plan beside a run of the command line.

use core::time::Duration;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use tokio::process::Command as Process;
use toolbox_exec::EventSink;
use toolbox_plan::protocol::{Answer, Event, Mode};
use toolbox_plan::{HostName, PingCount, PingTimeout, Plan, PlannedAction, Step, UserAction};

use super::{PLAN, events_script, root_plan, run, shell};
use crate::apply::{ApplyCommand, Launcher, Report, spawn};
use crate::run_lock::{mark, try_hold};
use crate::waking::Wake;

struct Beside(PathBuf);

impl Launcher for Beside {
    fn command(&self) -> Process {
        shell(&events_script(&[Event::Done]))
    }

    fn mode(&self) -> Mode {
        Mode::Run
    }

    fn run_lock(&self) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn user_steps(
        &self,
        _steps: &[Step<UserAction>],
        _answers: Receiver<Answer>,
        _sink: &mut dyn EventSink,
    ) -> bool {
        true
    }
}

#[tokio::test]
async fn a_plan_beside_a_command_that_runs_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("run.lock");
    let command = try_hold(&path).unwrap();

    let refused = run(root_plan(), Beside(path.clone())).await;
    assert_eq!(refused, [Report::Busy { plan: PLAN }]);

    drop(command);
    let ran = run(root_plan(), Beside(path.clone())).await;
    assert!(
        matches!(ran[0], Report::PlanStarted { plan: _, steps: _ }),
        "{ran:?}"
    );
    assert!(try_hold(&path).unwrap().is_some(), "the end lets go");
}

/// The window's notice of the refusal would stay for good otherwise.
#[tokio::test]
async fn the_end_of_the_command_that_ran_is_told_once() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("run.lock");
    let command = try_hold(&path).unwrap();
    let handle = tokio::runtime::Handle::current();
    let service = spawn(&handle, Wake::none(), Arc::new(Beside(path)));
    let reports = async |count: usize| {
        let mut seen = Vec::new();
        while seen.len() < count {
            tokio::time::sleep(Duration::from_millis(5)).await;
            seen.extend(service.reports.try_iter());
        }

        seen
    };

    service.send(ApplyCommand::Run {
        id: PLAN,
        plan: root_plan(),
    });
    assert_eq!(reports(1).await, [Report::Busy { plan: PLAN }]);

    drop(command);
    let ended = tokio::time::timeout(Duration::from_secs(10), reports(1)).await;
    assert_eq!(ended.unwrap(), [Report::OthersEnded]);

    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(service.reports.try_iter().count(), 0);
}

/// The window was killed, so the next one has nothing else to tell from.
#[tokio::test]
async fn a_plan_that_was_cut_off_is_told_at_the_next_start() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("run.lock");
    let killed = try_hold(&path).unwrap().unwrap();
    mark(&killed).unwrap();
    drop(killed);

    let ran = run(root_plan(), Beside(path.clone())).await;
    assert_eq!(ran[0], Report::CutOff);
    assert!(
        matches!(ran[1], Report::PlanStarted { plan: _, steps: _ }),
        "{ran:?}"
    );

    let next = run(root_plan(), Beside(path)).await;
    assert!(!next.contains(&Report::CutOff), "{next:?}");
}

/// A ping changes nothing a command could meet.
#[tokio::test]
async fn a_plan_that_changes_nothing_runs_beside_a_command() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("run.lock");
    let _command = try_hold(&path).unwrap();
    let ping = PlannedAction::User(UserAction::Ping {
        host: HostName::new("archlinux.org").unwrap(),
        count: PingCount::new(1).unwrap(),
        timeout: PingTimeout::new(1).unwrap(),
    });

    let ran = run(Plan::new([ping]), Beside(path)).await;
    assert!(
        matches!(ran[0], Report::PlanStarted { plan: _, steps: _ }),
        "{ran:?}"
    );
}

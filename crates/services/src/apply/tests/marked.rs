//! The queue's file around a run.

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use tokio::sync::oneshot;

use super::*;
use crate::apply::spawn;
use crate::run_lock::try_hold;
use crate::testing::PATIENCE;
use crate::waking::Wake;

struct Locked {
    helper: FakeLauncher,
    lock: PathBuf,
}

impl Launcher for Locked {
    fn command(&self) -> Process {
        self.helper.command()
    }

    fn mode(&self) -> Mode {
        Mode::Run
    }

    fn run_lock(&self) -> Option<PathBuf> {
        Some(self.lock.clone())
    }
}

/// The helper notes whether the marks were written when it began.
#[tokio::test(flavor = "multi_thread")]
async fn the_helper_starts_once_the_marks_are_written() {
    let folder = TempDir::new().unwrap();
    let marks = folder.path().join("marks");
    let seen = folder.path().join("seen");
    let writes = marks.clone();
    let written = tokio::task::spawn_blocking(move || {
        std::thread::sleep(Duration::from_millis(400));
        fs::write(writes, "").unwrap();
    });

    let (unsettled, settled) = oneshot::channel();
    drop(unsettled);

    let script = format!(
        "[ -e {} ] && touch {}; {}",
        marks.display(),
        seen.display(),
        events_script(&[Event::Done])
    );

    serve_all(
        FakeLauncher {
            script,
            mode: Mode::Run,
        },
        vec![ApplyCommand::Run {
            id: PLAN,
            plan: root_plan(),
            marked: Marked::new(written, settled),
        }],
    )
    .await;

    assert!(seen.exists(), "a step could run before the marks");
}

/// A command that waits for the lock reads the queue as soon as it has it.
#[tokio::test(flavor = "multi_thread")]
async fn the_run_lock_is_held_until_the_queue_is_settled() {
    let folder = TempDir::new().unwrap();
    let lock = folder.path().join("run.lock");
    let (unsettled, settled) = oneshot::channel();
    let handle = tokio::runtime::Handle::current();
    let service = spawn(
        &handle,
        Wake::none(),
        Arc::new(Locked {
            helper: FakeLauncher {
                script: events_script(&[Event::Done]),
                mode: Mode::Run,
            },
            lock: lock.clone(),
        }),
    );

    service.send(ApplyCommand::Run {
        id: PLAN,
        plan: root_plan(),
        marked: Marked::new(handle.spawn(async {}), settled),
    });

    tokio::time::timeout(PATIENCE, async {
        while !service
            .reports
            .try_iter()
            .any(|report| matches!(report, Report::PlanFinished { succeeded: _ }))
        {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        try_hold(&lock).unwrap().is_none(),
        "the queue still says started"
    );

    drop(unsettled);
    tokio::time::timeout(PATIENCE, async {
        while try_hold(&lock).unwrap().is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

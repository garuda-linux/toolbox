//! The run lock of a plan, and the end of the command that kept it.

use core::time::Duration;
use std::fs::File;
use std::io;
use std::path::PathBuf;

use tokio::sync::mpsc::UnboundedReceiver;
use toolbox_plan::Plan;

use super::handle::Reporter;
use super::{ApplyCommand, Launcher, Report};
use crate::run_lock;

/// How soon a refused plan's notice goes once the command ended.
const LOOK: Duration = Duration::from_millis(500);

/// A command of the command line has the lock at the path.
pub(super) struct CommandRuns(PathBuf);

/// The run lock of a plan that needed one, marked until the plan ended.
pub(super) struct Alone(Option<File>);

impl Alone {
    /// Takes the mark. The lock goes with the returned file.
    #[must_use = "the lock is let go before the queue is settled"]
    pub(super) async fn end(self) -> Option<File> {
        let held = self.0?;

        tokio::task::spawn_blocking(move || {
            if let Err(error) = run_lock::clear(&held) {
                tracing::warn!("the run's mark stays: {error}");
            }

            held
        })
        .await
        .ok()
    }
}

/// Holds the run lock for a plan that needs it. A lock that cannot be
/// tried is logged and the plan runs, as a broken state folder must not
/// keep the system from being repaired.
pub(super) async fn alone(plan: &Plan, launcher: &dyn Launcher) -> Result<Alone, CommandRuns> {
    let Some(path) = launcher.run_lock().filter(|_| plan.changes_system()) else {
        return Ok(Alone(None));
    };

    match tried(path.clone()).await {
        Ok(Some(held)) => Ok(Alone(marked(held).await)),
        Ok(None) => Err(CommandRuns(path)),
        Err(error) => {
            tracing::warn!("cannot tell whether a command runs: {error}");
            Ok(Alone(None))
        }
    }
}

/// The next command. While a plan is `refused` for a command that runs,
/// this looks for that command's end and reports it once. The look ends
/// before a command is taken, so it never keeps the lock from its plan.
pub(super) async fn next(
    commands: &mut UnboundedReceiver<ApplyCommand>,
    refused: &mut Option<CommandRuns>,
    reporter: &Reporter,
) -> Option<ApplyCommand> {
    while let Some(CommandRuns(path)) = refused {
        if let Ok(command) = tokio::time::timeout(LOOK, commands.recv()).await {
            return command;
        }

        // A lock that cannot be tried refuses no plan either.
        if !matches!(tried(path.clone()).await, Ok(None)) {
            *refused = None;

            reporter.report(Report::OthersEnded);
        }
    }

    commands.recv().await
}

/// Whether the last plan's program ended before the plan. Told once.
pub(super) async fn was_cut(path: Option<PathBuf>) -> bool {
    let Some(path) = path else {
        return false;
    };

    blocking(move || run_lock::was_cut(&path))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!("cannot tell whether the last run was cut off: {error}");
            false
        })
}

/// `held` with the mark of a run. Without it only the note after a killed
/// window is missing.
async fn marked(held: File) -> Option<File> {
    tokio::task::spawn_blocking(move || {
        if let Err(error) = run_lock::mark(&held) {
            tracing::warn!("the run has no mark: {error}");
        }

        held
    })
    .await
    .ok()
}

async fn tried(path: PathBuf) -> io::Result<Option<File>> {
    blocking(move || run_lock::try_hold(&path)).await
}

async fn blocking<T>(work: impl FnOnce() -> io::Result<T> + Send + 'static) -> io::Result<T>
where
    T: Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(io::Error::other)
        .flatten()
}

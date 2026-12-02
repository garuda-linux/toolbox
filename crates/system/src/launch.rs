//! Starting a program as the user, in its own process group, and waiting for
//! its end. The caller decides where its stderr goes, a program's stdin and
//! stdout are closed.

#[cfg(test)]
mod tests;

use core::fmt::Debug;
use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;

use futures_lite::future::Boxed;
use tokio::process::Command;

/// Why a program could not be run to its end.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The program did not start, as its file is missing or not executable.
    #[error("the program did not start")]
    NotStarted(#[source] Arc<io::Error>),
    /// It started, but its end could not be waited for.
    #[error("the program's end could not be waited for")]
    Lost(#[source] Arc<io::Error>),
}

/// Runs programs. Tests answer from a fake.
pub trait ProgramRunner: Debug + Send + Sync {
    /// Starts `program` with `args` and returns its exit status once it ends.
    fn run(
        &self,
        program: PathBuf,
        args: Vec<String>,
        stderr: Option<File>,
    ) -> Boxed<Result<ExitStatus, RunError>>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemRunner;

impl ProgramRunner for SystemRunner {
    fn run(
        &self,
        program: PathBuf,
        args: Vec<String>,
        stderr: Option<File>,
    ) -> Boxed<Result<ExitStatus, RunError>> {
        Box::pin(run(program, args, stderr))
    }
}

async fn run(
    program: PathBuf,
    args: Vec<String>,
    stderr: Option<File>,
) -> Result<ExitStatus, RunError> {
    let name = program.display().to_string();
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(stderr.map_or_else(Stdio::null, Stdio::from))
        .process_group(0)
        .spawn()
        .map_err(|error| RunError::NotStarted(Arc::new(error)))?;

    tracing::info!("started {name}");
    child
        .wait()
        .await
        .map_err(|error| RunError::Lost(Arc::new(error)))
}

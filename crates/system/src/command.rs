//! Read-only programs the adapters ask.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::ffi::OsStr;
use std::io;
use std::os::unix::process::CommandExt as _;
use std::process::{Command, ExitStatus};
use std::sync::Arc;
use std::time::Instant;

use rustix::process::Signal;
use toolbox_exec::{CaptureError, Environment, Policy, run_captured};
use toolbox_pty::strip_ansi;

use crate::error::{ProbeError, SourceError, Stop, from_io};

/// How long a program may take. A hung `checkupdates` would otherwise
/// hold its probe for the whole session.
pub const DEADLINE: Duration = Duration::from_secs(120);

/// How long a program may take that asks only this computer, and answers
/// within a second. The pages wait for the slowest of them.
const LOCAL_DEADLINE: Duration = Duration::from_secs(20);

/// How long a program past its deadline may clean up after SIGTERM.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// The output of a probe, far above the largest real one, such as the unit
/// file list, so a runaway program cannot fill the memory.
const MAX_OUTPUT_BYTES: usize = 16 << 20;

/// English error text in the log, whatever the user's locale.
const ENGLISH: [(&str, &str); 2] = [("LANG", "C"), ("LC_ALL", "C")];

/// How many characters of an unreadable output a message quotes.
const QUOTED: usize = 80;

/// A program that ran to its end, whatever its exit status. For programs
/// whose exit code is an answer, like `checkupdates` (2: no updates).
pub struct Finished {
    /// The program and its arguments, for messages.
    pub command_line: String,
    pub status: ExitStatus,
    /// Lossy UTF-8.
    pub stdout: String,
    /// Lossy UTF-8.
    pub stderr: String,
}

impl Finished {
    /// What it printed, or its failure.
    pub fn answer(self) -> Result<String, ProbeError> {
        if self.status.success() {
            Ok(self.stdout)
        } else {
            Err(self.failure())
        }
    }

    /// The failure with the first line of stderr. Escape sequences are
    /// stripped, as progress bars and colours are no text for a Label.
    pub fn failure(&self) -> ProbeError {
        let stderr = strip_ansi(self.stderr.lines().next().unwrap_or_default().trim());

        ProbeError::Failed(SourceError::Command {
            command_line: self.command_line.clone(),
            status: self.status,
            stderr,
        })
    }

    /// The failure of an output that holds nothing its reader knows, with
    /// the first line of it. `None` when nothing was printed.
    pub fn unreadable(&self) -> Option<ProbeError> {
        let line = self.stdout.lines().find(|line| !line.trim().is_empty())?;

        Some(ProbeError::Failed(SourceError::UnreadableOutput {
            command_line: self.command_line.clone(),
            line: toolbox_text::plain_up_to(line.trim(), QUOTED).to_string(),
        }))
    }
}

/// What `program` printed on success. A program that cannot be found is
/// unavailable, one that exits with an error or runs past [`DEADLINE`]
/// has failed.
pub fn output(program: &OsStr, args: &[&str]) -> Result<String, ProbeError> {
    run(program, args)?.answer()
}

/// [`run_within`] the usual [`DEADLINE`].
pub fn run(program: &OsStr, args: &[&str]) -> Result<Finished, ProbeError> {
    run_within(program, args, DEADLINE)
}

/// [`run_within`] the [`LOCAL_DEADLINE`].
pub fn run_local(program: &OsStr, args: &[&str]) -> Result<Finished, ProbeError> {
    run_within(program, args, LOCAL_DEADLINE)
}

/// Runs `program` to its end. A program that cannot be started is an
/// error (missing means unavailable, anything else failed), and so is one
/// that runs past `deadline`: it and everything it started get SIGTERM,
/// then SIGKILL after a grace.
fn run_within(program: &OsStr, args: &[&str], deadline: Duration) -> Result<Finished, ProbeError> {
    let started = Instant::now();
    let command_line = format!("{} {}", program.display(), args.join(" "));
    let mut command = Command::new(program);

    command.args(args);
    ends_with_us(&mut command, || Ok(()));

    let policy = Policy::tail(MAX_OUTPUT_BYTES)
        .capped()
        .within(deadline)
        .term_first(STOP_GRACE);

    let stopped = |why| {
        ProbeError::Failed(SourceError::Stopped {
            command_line: command_line.clone(),
            why,
        })
    };

    let exited = run_captured(
        &mut command,
        Environment::Inherited,
        &ENGLISH,
        &policy,
        &Arc::default(),
    )
    .map_err(|error| match error {
        CaptureError::Missing => ProbeError::Unavailable,
        CaptureError::Failed(error) => from_io(&command_line, error),
        CaptureError::TimedOut => ProbeError::Failed(SourceError::TimedOut {
            command_line: command_line.clone(),
            after: deadline,
        }),
        CaptureError::Cancelled => stopped(Stop::Cancelled),
        CaptureError::TooLarge => stopped(Stop::TooLarge),
    })?;

    tracing::debug!(
        "{command_line}: {} after {} ms",
        exited.status,
        started.elapsed().as_millis()
    );

    Ok(Finished {
        command_line,
        status: exited.status,
        stdout: text(&exited.output),
        stderr: text(&exited.errors),
    })
}

/// Has `command` get SIGTERM once the thread that starts it is gone, as it is
/// when a signal ends this process and no deadline watches the program any
/// longer. `also` runs in the child too and may only make system calls. A
/// setuid program such as pkexec keeps none of it.
pub fn ends_with_us(command: &mut Command, also: fn() -> io::Result<()>) {
    let parent = rustix::process::getpid();

    #[expect(
        unsafe_code,
        reason = "pre_exec runs in the child between fork and exec"
    )]
    // SAFETY: only async-signal-safe syscalls run between fork and exec,
    // and they touch no memory of the parent.
    unsafe {
        command.pre_exec(move || {
            rustix::process::set_parent_process_death_signal(Some(Signal::TERM))?;
            also()?;

            if rustix::process::getppid() != Some(parent) {
                return Err(rustix::io::Errno::SRCH.into());
            }

            Ok(())
        });
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

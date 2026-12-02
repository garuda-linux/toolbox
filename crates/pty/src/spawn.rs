//! Starting a program with a new pseudo-terminal as its controlling
//! terminal, with the failing stage named in every error.

use core::ptr;
use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Stdio};

#[cfg(test)]
mod tests;

use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};

use crate::PtyCommand;
use crate::size::winsize;

/// A failed stage of a start or a run. A bare errno never says which step
/// went wrong.
#[derive(Debug, thiserror::Error)]
#[error("{stage}: {source}")]
pub struct StageError {
    stage: String,
    #[source]
    source: io::Error,
}

/// `error` with the `stage` that failed, of the same kind as `error`.
pub fn stage_error<E>(stage: impl Into<String>, error: E) -> io::Error
where
    E: Into<io::Error>,
{
    let source = error.into();

    io::Error::new(
        source.kind(),
        StageError {
            stage: stage.into(),
            source,
        },
    )
}

/// Starts `command` with the slave side as stdin, stdout and stderr and as
/// its controlling terminal. Returns the child and the master side.
///
/// # Errors
///
/// When a terminal stage or the spawn itself fails. The message names the
/// stage.
pub fn spawn(command: &PtyCommand) -> io::Result<(Child, File)> {
    let (master, slave) = open_terminal()?;

    rustix::termios::tcsetwinsize(&slave, winsize(command.terminal_size()))
        .map_err(|error| stage_error("size a terminal", error))?;

    let mut process = command.to_command();
    let umask = command.child_umask();
    process
        .stdin(Stdio::from(slave.try_clone()?))
        .stdout(Stdio::from(slave.try_clone()?))
        .stderr(Stdio::from(slave));

    #[expect(
        unsafe_code,
        reason = "pre_exec runs in the child between fork and exec"
    )]
    // SAFETY: only async-signal-safe syscalls run between fork and exec:
    // the default SIGINT and SIGQUIT and no blocked signals, a new
    // session, then the terminal on stdin as its controlling tty.
    unsafe {
        process.pre_exec(move || {
            default_signals()?;
            rustix::process::setsid()?;
            rustix::process::ioctl_tiocsctty(rustix::stdio::stdin())?;

            if let Some(mask) = umask {
                rustix::process::umask(mask);
            }

            Ok(())
        });
    }

    let child = process
        .spawn()
        .map_err(|error| stage_error(format!("start {}", command.program().display()), error))?;

    Ok((child, File::from(master)))
}

/// A new terminal: its master side, non-blocking, and its slave side.
fn open_terminal() -> io::Result<(OwnedFd, File)> {
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)
        .map_err(|error| stage_error("open a terminal master", error))?;

    grantpt(&master).map_err(|error| stage_error("grant a terminal", error))?;
    unlockpt(&master).map_err(|error| stage_error("unlock a terminal", error))?;

    // Input to a program that stopped reading would otherwise block the
    // thread that also watches for a cancel.
    rustix::io::ioctl_fionbio(&master, true)
        .map_err(|error| stage_error("make a terminal non-blocking", error))?;
    let name =
        ptsname(&master, Vec::new()).map_err(|error| stage_error("name a terminal", error))?;

    // Without O_NOCTTY a session leader that has no terminal, such as the
    // app from an autostart or `setsid`, would take this one: the program
    // could not, and the app would get its hangup.
    let slave = File::options()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOCTTY)
        .open(Path::new(OsStr::from_bytes(name.to_bytes())))
        .map_err(|error| stage_error("open a terminal slave", error))?;

    Ok((master, slave))
}

/// An app started with SIGINT ignored, as a script's `&` does, passes that
/// on to every program it starts, which then shrugs off Cancel's Ctrl+C.
/// The program gets the defaults a terminal gives it.
#[expect(
    unsafe_code,
    reason = "signal dispositions and the mask have no safe wrapper in rustix"
)]
fn default_signals() -> io::Result<()> {
    for signal in [libc::SIGINT, libc::SIGQUIT] {
        // SAFETY: `signal` is async-signal-safe and touches no memory.
        let previous = unsafe { libc::signal(signal, libc::SIG_DFL) };
        if previous == libc::SIG_ERR {
            return Err(io::Error::last_os_error());
        }
    }

    // SAFETY: an all-zero `sigset_t` is a valid value to fill.
    let mut none = unsafe { core::mem::zeroed::<libc::sigset_t>() };

    // SAFETY: `none` lives on this frame for the call.
    unsafe { libc::sigemptyset(&raw mut none) };

    // SAFETY: async-signal-safe, `none` lives on this frame for the call.
    let set = unsafe { libc::sigprocmask(libc::SIG_SETMASK, &raw const none, ptr::null_mut()) };
    if set != 0_i32 {
        return Err(io::Error::last_os_error());
    }

    Ok(())
}

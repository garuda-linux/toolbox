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
#[error("{stage}: {error}")]
pub struct StageError {
    stage: String,
    error: io::Error,
}

/// `error` with the `stage` that failed, of the same kind as `error`.
pub fn stage_error<E>(stage: impl Into<String>, error: E) -> io::Error
where
    E: Into<io::Error>,
{
    let error = error.into();

    io::Error::new(
        error.kind(),
        StageError {
            stage: stage.into(),
            error,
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

/// Ignores Ctrl+\ in a child of the terminal's foreground process group.
///
/// The default would end it with a core dump. Call it between fork and
/// exec, an ignored signal stays ignored across exec.
///
/// # Errors
///
/// When the disposition cannot be set.
#[expect(
    unsafe_code,
    reason = "signal dispositions have no safe wrapper in rustix"
)]
pub fn ignore_quit() -> io::Result<()> {
    // SAFETY: `signal` is async-signal-safe and touches no memory.
    let previous = unsafe { libc::signal(libc::SIGQUIT, libc::SIG_IGN) };
    if previous == libc::SIG_ERR {
        return Err(io::Error::last_os_error());
    }

    Ok(())
}

/// Keeps Ctrl+Z from a child of the terminal's foreground process group, also
/// from one that watches it. Its parent stops it with `SIGSTOP`.
///
/// Call it between fork and exec, a blocked signal stays blocked across exec.
///
/// # Errors
///
/// When the mask cannot be set.
#[expect(unsafe_code, reason = "signal masks have no safe wrapper in rustix")]
pub fn block_ctrl_z() -> io::Result<()> {
    // SAFETY: an all-zero `sigset_t` is a valid value to fill.
    let mut stop = unsafe { core::mem::zeroed::<libc::sigset_t>() };

    // SAFETY: `stop` lives on this frame for the call.
    unsafe { libc::sigemptyset(&raw mut stop) };

    // SAFETY: as above.
    unsafe { libc::sigaddset(&raw mut stop, libc::SIGTSTP) };

    // SAFETY: async-signal-safe, `stop` lives on this frame for the call.
    let set = unsafe { libc::sigprocmask(libc::SIG_BLOCK, &raw const stop, ptr::null_mut()) };
    if set != 0_i32 {
        return Err(io::Error::last_os_error());
    }

    Ok(())
}

//! What Ctrl+Z and Ctrl+C do to this process.

use core::{mem, ptr};
use std::io;

/// Stops this process as the default of Ctrl+Z does, until it is continued.
/// SIGSTOP would also stop a process no shell can continue, where the kernel
/// drops Ctrl+Z.
///
/// # Errors
///
/// When the disposition cannot be changed.
#[expect(
    unsafe_code,
    reason = "signal dispositions have no safe wrapper in rustix"
)]
pub fn suspend() -> io::Result<()> {
    // SAFETY: an all-zero `sigaction` is a valid one: `SIG_DFL`, no flags and
    // no blocked signals.
    let default = unsafe { mem::zeroed::<libc::sigaction>() };

    // SAFETY: as above, the call below fills it.
    let mut watched = unsafe { mem::zeroed::<libc::sigaction>() };

    // SAFETY: both live on this frame for the call.
    checked(unsafe { libc::sigaction(libc::SIGTSTP, &raw const default, &raw mut watched) })?;

    // SAFETY: only sends a signal to this thread, which stops the process
    // before the call returns.
    let raised = checked(unsafe { libc::raise(libc::SIGTSTP) });

    // SAFETY: `watched` is what the first call read, on this frame.
    checked(unsafe { libc::sigaction(libc::SIGTSTP, &raw const watched, ptr::null_mut()) })?;

    raised
}

/// Gives an ignored Ctrl+C its default back, for this process and the
/// programs it starts. A shell without job control ignores it in what it
/// starts with `&`. A Ctrl+C that is watched stays so.
///
/// # Errors
///
/// When the disposition cannot be read or changed.
#[expect(
    unsafe_code,
    reason = "signal dispositions have no safe wrapper in rustix"
)]
pub fn heed_interrupt() -> io::Result<()> {
    // SAFETY: an all-zero `sigaction` is a valid value to fill.
    let mut current = unsafe { mem::zeroed::<libc::sigaction>() };

    // SAFETY: only reads the disposition into `current`, on this frame.
    checked(unsafe { libc::sigaction(libc::SIGINT, ptr::null(), &raw mut current) })?;
    if current.sa_sigaction != libc::SIG_IGN {
        return Ok(());
    }

    // SAFETY: `signal` touches no memory.
    if unsafe { libc::signal(libc::SIGINT, libc::SIG_DFL) } == libc::SIG_ERR {
        return Err(io::Error::last_os_error());
    }

    Ok(())
}

fn checked(result: libc::c_int) -> io::Result<()> {
    if result == 0_i32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

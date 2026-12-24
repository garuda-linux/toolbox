//! Ctrl+Z at the password question. The shell puts its own modes on the
//! terminal while the command rests and leaves them there on `fg`, and
//! `pkttyagent` never switches the echo off a second time, so the password
//! would show. The command line does it in its place. The agent never gets
//! Ctrl+Z and rests before the modes are read, so they are those of the open
//! question.

use std::fs::File;
use std::io;
use std::os::fd::AsFd as _;

use rustix::process::Signal;
use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};
use tokio::runtime::Handle;
use tokio::signal::unix::{SignalKind, signal};

use crate::agent;
use crate::terminal::in_foreground;

/// Keeps the echo of `tty` off over a stop from now on. The command still
/// stops as every other one does.
///
/// # Errors
///
/// When a signal cannot be watched. Then its default stays.
pub fn watch(runtime: &Handle, tty: File) -> io::Result<()> {
    let _runtime = runtime.enter();
    let mut stops = signal(SignalKind::from_raw(Signal::TSTP.as_raw()))?;
    let mut continues = signal(SignalKind::from_raw(Signal::CONT.as_raw()))?;

    drop(runtime.spawn(async move {
        let mut quiet = None;

        loop {
            tokio::select! {
                Some(()) = stops.recv() => {
                    agent::pause();
                    quiet = quiet_modes(&tty);

                    if let Err(error) = toolbox_pty::suspend() {
                        tracing::warn!("Ctrl+Z could not stop the command: {error}");
                    }

                    agent::resume();
                }
                // `bg` continues it too, and only `fg` gives the terminal back.
                Some(()) = continues.recv() => {
                    if in_foreground(tty.as_fd())
                        && let Some(modes) = quiet.take()
                        && let Err(error) = tcsetattr(&tty, OptionalActions::Now, &modes)
                    {
                        tracing::warn!("the terminal's echo stays on: {error}");
                    }
                }
                else => return,
            }
        }
    }));

    Ok(())
}

/// The modes of `tty` while its echo is off.
fn quiet_modes(tty: &File) -> Option<Termios> {
    tcgetattr(tty)
        .ok()
        .filter(|modes| !modes.local_modes.contains(LocalModes::ECHO))
}

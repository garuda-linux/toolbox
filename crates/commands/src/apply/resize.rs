//! The running program draws in the terminal's size less the gutter, so
//! its lines and bars fit behind it. A resize of the terminal reaches the
//! program too.

#[cfg(test)]
mod tests;

use std::io::IsTerminal as _;

use crossbeam_channel::{Receiver, TrySendError};
use tokio::runtime::Handle;
use tokio::signal::unix::{SignalKind, signal};
use toolbox_plan::protocol::TerminalSize;

use super::show::GUTTER_WIDTH;

/// Standard output's size in columns and rows, `None` off a terminal.
pub fn terminal() -> Option<(u16, u16)> {
    let stdout = std::io::stdout();
    if !stdout.is_terminal() {
        return None;
    }

    let size = rustix::termios::tcgetwinsize(&stdout).ok()?;
    Some((size.ws_col, size.ws_row))
}

/// The pty's size for a terminal of `columns` and `rows`. The helper
/// clamps it to what programs can draw in.
pub const fn program_size(columns: u16, rows: u16) -> TerminalSize {
    TerminalSize {
        columns: columns.saturating_sub(GUTTER_WIDTH),
        rows,
    }
}

/// Ready after each SIGWINCH. One slot is enough, the size is read anew.
pub fn listen(runtime: &Handle) -> Receiver<()> {
    let (wake, woken) = crossbeam_channel::bounded(1);
    let _runtime = runtime.enter();

    match signal(SignalKind::window_change()) {
        Ok(mut changes) => {
            drop(runtime.spawn(async move {
                while changes.recv().await.is_some() {
                    if wake.try_send(()) == Err(TrySendError::Disconnected(())) {
                        break;
                    }
                }
            }));
        }
        Err(error) => tracing::warn!("a resized terminal will not reach the program: {error}"),
    }

    woken
}

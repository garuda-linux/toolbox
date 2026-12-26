//! Programs in a pseudo-terminal, and their output made fit for a GUI
//! console. Linked by the root helper and the app, so it stays free of an
//! async runtime.
//!
//! A caller spawns a [`Session`], reads its [`Chunk`]s and types into it.
//! Cancelling and waiting are polled, so a session's only threads are the
//! output reader and the input writer. A session dropped before its
//! program ended, or one that failed to start, adds a `pty-reap` thread
//! that waits for the killed program.

mod ansi;
mod cancel;
mod command;
mod reader;
mod runs;
mod session;
mod size;
mod spawn;
mod style;
mod suspend;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod writer;

pub use ansi::{Screen, cut_ansi, is_plain_text_char, strip_ansi};
pub use cancel::{Signal, signal_group};
pub use command::PtyCommand;
pub use reader::Chunk;
pub use runs::styled_lines;
pub use session::{Exit, Session, has_ended};
pub use size::{DEFAULT_SIZE, TerminalSize, clamped};
pub use spawn::{StageError, block_ctrl_z, ignore_quit};
pub use style::{Color, Run, Style};
pub use suspend::{heed_interrupt, suspend};

//! The real terminal behind the question before a change, and behind a
//! password asked without echo. Questions go to `/dev/tty`, so they show
//! even when standard output goes to a file.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::fs::{File, OpenOptions};
use std::io::{BufRead as _, BufReader, IsTerminal as _, Read, Write as _};
use std::os::fd::{AsFd as _, BorrowedFd};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::termios::{
    LocalModes, OptionalActions, SpecialCodeIndex, Termios, tcgetattr, tcsetattr,
};
use toolbox_cli::confirm::{Interrupted, Prompt};
use toolbox_cli::output::{ColorMode, Paint};
use toolbox_plan::MAX_PASSWORD_BYTES;
use zeroize::{Zeroize as _, Zeroizing};

/// Room for a password and a `\r` before the line break, a longer line is
/// refused.
const LINE_BYTES: usize = MAX_PASSWORD_BYTES + 1;

/// Standard input and output for the question before a change: both must
/// be a terminal, an answer piped in could not have read the question.
#[derive(Clone, Copy, Debug)]
pub struct Terminal {
    /// `--color`, for the question.
    pub color: ColorMode,
}

impl Prompt for Terminal {
    fn is_terminal(&self) -> bool {
        std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
    }

    fn ask(&mut self, question: &str) -> Option<String> {
        let mut tty = tty()?;

        // The terminal is one by definition, the flags and NO_COLOR still count.
        let paint = Paint::new(super::out::style_on(self.color, true));
        write!(tty, "{} ", paint.question(question.trim_end())).ok()?;
        tty.flush().ok()?;

        let mut answer = String::new();
        let read = BufReader::new(tty).read_line(&mut answer).ok()?;
        (read > 0).then_some(answer)
    }

    fn secret(&mut self, question: &str) -> Result<Option<String>, Interrupted> {
        let Some(mut tty) = tty() else {
            return Ok(None);
        };

        let Some(quiet) = Quiet::on(&tty, Wait::ForInput) else {
            return Ok(None);
        };

        write!(tty, "{question}").ok();
        tty.flush().ok();
        let typed = read_secret(&mut tty);
        writeln!(tty).ok();
        drop(quiet);

        match typed {
            Typed::Line(answer) => Ok(Some(answer)),
            Typed::Closed => Ok(None),
            Typed::Cancelled => Err(Interrupted),
        }
    }

    fn line(&mut self) -> Option<String> {
        read_line_from(std::io::stdin().as_fd())
    }
}

/// The terminal without echo, line editing or Ctrl+C as a signal, until
/// dropped. Ctrl+C reaches the reader as a byte instead, so no signal can
/// end the program while the echo is off.
struct Quiet {
    tty: File,
    saved: Termios,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wait {
    ForInput,
    /// A read gives up after a tenth of a second, so the caller can look
    /// whether the answer is still wanted.
    Tenth,
}

struct Waiting<'read> {
    tty: &'read File,
    wanted: &'read dyn Fn() -> bool,
}

impl Read for Waiting<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let read = self.tty.read(buf)?;
            if read > 0
                || !(self.wanted)()
                || typed_ahead(self.tty.as_fd(), Duration::ZERO) == Ahead::HungUp
            {
                return Ok(read);
            }
        }
    }
}

impl Quiet {
    fn on(tty: &File, wait: Wait) -> Option<Self> {
        // Cloned first: a failed clone after the change would leave the
        // terminal without echo and nothing to turn it back on.
        let kept = tty.try_clone().ok()?;
        let saved = tcgetattr(tty).ok()?;
        let mut quiet = saved.clone();
        quiet
            .local_modes
            .remove(LocalModes::ECHO | LocalModes::ICANON | LocalModes::ISIG);
        let (least, tenths) = match wait {
            Wait::ForInput => (1, 0),
            Wait::Tenth => (0, 1),
        };

        quiet.special_codes[SpecialCodeIndex::VMIN] = least;
        quiet.special_codes[SpecialCodeIndex::VTIME] = tenths;

        // Flush drops what was typed ahead, so it cannot become the secret.
        tcsetattr(tty, OptionalActions::Flush, &quiet).ok()?;

        Some(Self { tty: kept, saved })
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        if let Err(error) = tcsetattr(&self.tty, OptionalActions::Now, &self.saved) {
            tracing::warn!("the terminal's echo could not be turned back on: {error}");
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Typed {
    Line(String),
    Cancelled,
    /// Ctrl+D on an empty line, or the input ended before Return.
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ahead {
    Nothing,
    Typed,
    /// The other end is gone, so a read that gives nothing will never give more.
    HungUp,
}

/// The first line of `input`, read from the descriptor one byte at a time.
/// std's buffer would keep the bytes after the line, and a secret left
/// there is never wiped.
fn read_line_from(input: BorrowedFd<'_>) -> Option<String> {
    let mut line = [0_u8; LINE_BYTES];
    let mut length = 0;
    let mut byte = [0_u8];

    let complete = loop {
        match rustix::io::read(input, &mut byte) {
            Err(rustix::io::Errno::INTR) => {}
            Err(_) => break false,
            Ok(0) => break length > 0,
            Ok(_) if byte == *b"\n" => break true,
            Ok(_) => match line.get_mut(length) {
                Some(slot) => {
                    *slot = byte[0];
                    length += 1;
                }
                None => break false,
            },
        }
    };

    let text = complete
        .then(|| line.get(..length))
        .flatten()
        .and_then(|typed| core::str::from_utf8(typed).ok())
        .map(str::to_owned);

    line.zeroize();

    text
}

/// The program's question answered while a plan runs: one line typed
/// without echo, read while `wanted` says so.
pub fn hidden_line(wanted: &dyn Fn() -> bool) -> Option<Typed> {
    let tty = tty()?;
    let quiet = Quiet::on(&tty, Wait::Tenth)?;
    let mut waiting = Waiting { tty: &tty, wanted };
    let typed = read_secret(&mut waiting);
    writeln!(&tty).ok();
    drop(quiet);

    Some(typed)
}

fn tty() -> Option<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .ok()
}

/// Reads one secret line byte by byte from a terminal without line
/// editing: Return or a line feed ends it, Backspace takes back the last
/// character. A secret cut short is overwritten before it is dropped.
fn read_secret(input: &mut dyn Read) -> Typed {
    let mut typed: Vec<u8> = Vec::with_capacity(MAX_PASSWORD_BYTES + 1);
    let mut byte = [0_u8];

    let ended = loop {
        match input.read(&mut byte) {
            Ok(1) => {}
            Ok(_) => break Typed::Closed,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => {
                tracing::warn!("the terminal could not be read: {error}");
                break Typed::Closed;
            }
        }

        match byte {
            [b'\r' | b'\n'] => {
                break match String::from_utf8(core::mem::take(&mut typed)) {
                    Ok(line) => Typed::Line(line),
                    Err(error) => {
                        wipe(error.into_bytes());
                        Typed::Closed
                    }
                };
            }
            [0x03] => break Typed::Cancelled,
            [0x04] if typed.is_empty() => break Typed::Closed,
            [0x7f | 0x08] => {
                // A whole character goes, not the last byte of it.
                while let Some(last) = typed.pop() {
                    if last & 0b1100_0000 != 0b1000_0000 {
                        break;
                    }
                }
            }
            [other] if typed.len() < typed.capacity() => typed.push(other),
            [_] => {}
        }
    };

    wipe(typed);
    ended
}

/// The line without its line break, in place, so no copy of a secret is
/// left behind.
pub fn without_line_end(mut line: String) -> String {
    let kept = line.trim_end_matches(['\n', '\r']).len();
    line.truncate(kept);
    line
}

pub fn wipe(text: impl Into<Vec<u8>>) {
    drop(Zeroizing::<Vec<u8>>::new(text.into()));
}

/// What waits in `input` after at most `wait`.
pub fn typed_ahead(input: BorrowedFd<'_>, wait: Duration) -> Ahead {
    let mut fds = [PollFd::from_borrowed_fd(input, PollFlags::IN)];
    let timeout = Timespec::try_from(wait).ok();

    match poll(&mut fds, timeout.as_ref()) {
        Ok(ready) if ready > 0 => {
            if fds[0]
                .revents()
                .intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL)
            {
                Ahead::HungUp
            } else {
                Ahead::Typed
            }
        }
        _ => Ahead::Nothing,
    }
}

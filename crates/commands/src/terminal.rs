//! The real terminal behind the question before a change, and behind a
//! password asked without echo. Questions go to `/dev/tty`, so they show
//! even when standard output goes to a file.

mod before;
#[cfg(test)]
mod tests;

use core::time::Duration;
use std::fs::{File, OpenOptions};
use std::io::{BufRead as _, BufReader, IsTerminal as _, Read, Write};
use std::os::fd::{AsFd as _, BorrowedFd};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::termios::{
    LocalModes, OptionalActions, SpecialCodeIndex, Termios, tcgetattr, tcsetattr,
};
use tokio::runtime::Handle;
use toolbox_cli::confirm::{Interrupted, NoLine, Prompt, Signal};
use toolbox_cli::output::{ColorMode, Paint, Stream};
use toolbox_plan::MAX_PASSWORD_BYTES;
use zeroize::{Zeroize as _, Zeroizing};

pub use self::before::AsBefore;
use crate::interrupt;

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

impl Terminal {
    /// For a secret question: signals are counted from here on, so one at
    /// the question ends it with the echo back on.
    pub fn listening(color: ColorMode, runtime: &Handle) -> Self {
        interrupt::listen(runtime);
        Self { color }
    }
}

impl Prompt for Terminal {
    fn is_terminal(&self) -> bool {
        std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
    }

    fn ask(&mut self, question: &str) -> Option<String> {
        let mut tty = tty()?;

        // The terminal is one by definition, the flags and NO_COLOR still count.
        let paint = Paint::new(super::out::style_on(self.color, Stream::Terminal));
        write!(tty, "{} ", paint.question(question.trim_end())).ok()?;
        tty.flush().ok()?;

        if !answered(tty.as_fd(), &interrupt::heard) {
            writeln!(tty).ok();
            return None;
        }

        read_answer(&tty, &mut &tty)
    }

    fn secret(&mut self, question: &str) -> Result<Option<String>, Interrupted> {
        let Some(mut tty) = tty() else {
            return Ok(None);
        };

        let Some(quiet) = Quiet::on(&tty) else {
            return Ok(None);
        };

        write!(tty, "{question}").ok();
        tty.flush().ok();
        let wanted = || interrupt::heard().is_none();
        let typed = read_secret(&mut Waiting {
            tty: &tty,
            wanted: &wanted,
        });

        writeln!(tty).ok();
        drop(quiet);

        secret_answer(typed, interrupt::heard())
    }

    fn line(&mut self) -> Result<String, NoLine> {
        read_line_from(std::io::stdin().as_fd())
    }
}

/// A script's standard input: no question can be asked.
#[cfg(test)]
pub struct NoTerminal;

#[cfg(test)]
impl Prompt for NoTerminal {
    fn is_terminal(&self) -> bool {
        false
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        None
    }
}

/// The terminal without echo, line editing or Ctrl+C as a signal, until
/// dropped. Ctrl+C reaches the reader as a byte instead, and every caller
/// runs [`interrupt::listen`] first, which counts SIGTERM and SIGHUP, so no
/// signal ends the program while the echo is off. A read gives up after a
/// tenth of a second, so the caller can look whether the answer is still
/// wanted.
struct Quiet {
    tty: File,
    saved: Termios,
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
    fn on(tty: &File) -> Option<Self> {
        // Cloned first: a failed clone after the change would leave the
        // terminal without echo and nothing to turn it back on.
        let kept = tty.try_clone().ok()?;
        let saved = tcgetattr(tty).ok()?;
        let mut quiet = saved.clone();
        quiet
            .local_modes
            .remove(LocalModes::ECHO | LocalModes::ICANON | LocalModes::ISIG);
        quiet.special_codes[SpecialCodeIndex::VMIN] = 0;
        quiet.special_codes[SpecialCodeIndex::VTIME] = 1;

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
fn read_line_from(input: BorrowedFd<'_>) -> Result<String, NoLine> {
    let mut line = [0_u8; LINE_BYTES];
    let mut length = 0;
    let mut byte = [0_u8];

    let ended = loop {
        match rustix::io::read(input, &mut byte) {
            Err(rustix::io::Errno::INTR) => {}
            Err(_) => break Err(NoLine::Missing),
            Ok(0) if length == 0 => break Err(NoLine::Missing),
            Ok(0) => break Ok(()),
            Ok(_) if byte == *b"\n" => break Ok(()),
            Ok(_) => match line.get_mut(length) {
                Some(slot) => {
                    *slot = byte[0];
                    length += 1;
                }
                None => break Err(NoLine::TooLong),
            },
        }
    };

    let text = ended.and_then(|()| {
        line.get(..length)
            .and_then(|typed| core::str::from_utf8(typed).ok())
            .map(str::to_owned)
            .ok_or(NoLine::Missing)
    });

    line.zeroize();

    text
}

/// Waits until `input` holds a whole line or ended, false once `heard`
/// names a signal. A terminal with line editing only wakes the wait for a
/// whole line.
fn answered(input: BorrowedFd<'_>, heard: &dyn Fn() -> Option<Signal>) -> bool {
    loop {
        if heard().is_some() {
            return false;
        }

        if typed_ahead(input, interrupt::LOOK_AGAIN) != Ahead::Nothing {
            return true;
        }
    }
}

/// The answer's line from `input`, `None` once the input is closed. The
/// terminal echoes no line break for input that ends before Return, so
/// `echo` gets it and the next output starts on a line of its own.
fn read_answer(input: impl Read, echo: &mut impl Write) -> Option<String> {
    let mut answer = String::new();
    let read = BufReader::new(input).read_line(&mut answer).ok();
    if !answer.ends_with('\n') {
        writeln!(echo).ok();
    }

    read.filter(|&read| read > 0).map(|_| answer)
}

/// A signal stops the question even after a whole line was typed, as the
/// command ends anyway.
fn secret_answer(typed: Typed, heard: Option<Signal>) -> Result<Option<String>, Interrupted> {
    match (typed, heard) {
        (Typed::Line(line), Some(signal)) => {
            wipe(line);
            Err(Interrupted(signal))
        }
        (Typed::Cancelled | Typed::Closed, Some(signal)) => Err(Interrupted(signal)),
        (Typed::Cancelled, None) => Err(Interrupted(Signal::Interrupt)),
        (Typed::Line(line), None) => Ok(Some(line)),
        (Typed::Closed, None) => Ok(None),
    }
}

/// The program's question answered while a plan runs: one line typed
/// without echo, read while `wanted` says so.
pub fn hidden_line(wanted: &dyn Fn() -> bool) -> Option<Typed> {
    let tty = tty()?;
    let quiet = Quiet::on(&tty)?;
    let mut waiting = Waiting { tty: &tty, wanted };
    let typed = read_secret(&mut waiting);
    writeln!(&tty).ok();
    drop(quiet);

    Some(typed)
}

pub fn tty() -> Option<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .ok()
}

/// The terminal, while a password can be typed for this command.
pub fn foreground_tty() -> Option<File> {
    tty().filter(|tty| in_foreground(tty.as_fd()))
}

/// Whether the command's process group owns its terminal. A read or a
/// mode change from the background stops the whole group, the helper too.
pub fn in_foreground(terminal: BorrowedFd<'_>) -> bool {
    rustix::termios::tcgetpgrp(terminal).is_ok_and(|group| group == rustix::process::getpgrp())
}

/// Reads one secret line byte by byte from a terminal without line
/// editing: Return or a line feed ends it, Backspace takes back the last
/// character. A secret cut short is overwritten before it is dropped.
fn read_secret(input: &mut dyn Read) -> Typed {
    // The step gets the line with its line break. Grown for that, the
    // buffer would free a copy of the secret unwiped.
    let mut typed: Vec<u8> = Vec::with_capacity(LINE_BYTES + 1);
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
            [other] if typed.len() < LINE_BYTES => typed.push(other),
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

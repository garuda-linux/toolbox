//! A spinner on standard error while a slow read runs, so a terminal shows
//! that something happens. Standard output stays the result alone.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::ffi::OsStr;
use std::io::{IsTerminal as _, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::thread::JoinHandle;

use toolbox_cli::output::{Glyph, Glyphs, Paint, Style};

const FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

const ASCII_FRAMES: [char; 4] = ['|', '/', '-', '\\'];

/// The time between frames, and before the first one, so a fast read
/// never flashes a spinner.
const PACE: Duration = Duration::from_millis(80);

const READING: &str = "Reading the system…";

const CLEAR: &str = "\r\u{1b}[2K";

/// A frame and the space after it.
const FRAME_WIDTH: usize = 2;

struct Spinner {
    stop: Option<SyncSender<()>>,
    drawing: Option<JoinHandle<()>>,
}

impl Spinner {
    fn on(
        out: impl Write + Send + 'static,
        text: &'static str,
        glyphs: Glyphs,
        first: Duration,
        width: Option<usize>,
    ) -> Self {
        let (stop, stopped) = sync_channel::<()>(0);
        let started = std::thread::Builder::new()
            .name("cli-spinner".to_owned())
            .spawn(move || {
                spin(
                    out,
                    |tick| drawn(tick, text, glyphs, width),
                    first,
                    &stopped,
                );
            });

        let drawing = started
            .inspect_err(|error| tracing::warn!("no spinner while reading: {error}"))
            .ok();

        Self {
            stop: Some(stop),
            drawing,
        }
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.stop.take();

        if let Some(drawing) = self.drawing.take()
            && drawing.join().is_err()
        {
            tracing::warn!("the spinner stopped unexpectedly");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spin {
    /// In the signs of the glyph set.
    Shown(Glyphs),
    /// For JSON output and `--quiet`.
    Hidden,
}

/// `read` behind a spinner, gone before the result prints. [`Spin::Hidden`],
/// standard error that is no terminal or a `TERM=dumb` one, which cannot
/// clear a line, show none.
pub fn while_reading<T>(spin: Spin, read: impl FnOnce() -> T) -> T {
    while_working(spin, READING, read)
}

/// [`while_reading`] with its own `text`.
pub fn while_working<T>(spin: Spin, text: &'static str, work: impl FnOnce() -> T) -> T {
    let spinner = match spin {
        Spin::Shown(glyphs)
            if wanted(
                std::io::stderr().is_terminal(),
                std::env::var_os("TERM").as_deref(),
            ) =>
        {
            Some(Spinner::on(
                std::io::stderr(),
                text,
                glyphs,
                PACE,
                columns(),
            ))
        }
        Spin::Shown(_) | Spin::Hidden => None,
    };

    let found = work();
    drop(spinner);
    found
}

fn wanted(terminal: bool, term: Option<&OsStr>) -> bool {
    terminal && term.is_none_or(|term| term != "dumb")
}

fn frame(tick: usize, glyphs: Glyphs) -> char {
    let frames: &[char] = match glyphs {
        Glyphs::Ascii => &ASCII_FRAMES,
        Glyphs::Nerd | Glyphs::Unicode => &FRAMES,
    };

    frames.get(tick % frames.len()).copied().unwrap_or(' ')
}

/// The frame and `text`, cut to end before the last of `width` columns:
/// a `\r` goes back to the start of the last line only, so a frame that
/// wraps would leave a line behind at every tick.
fn drawn(tick: usize, text: &str, glyphs: Glyphs, width: Option<usize>) -> String {
    let text = text.replace('…', glyphs.sign(Glyph::Cut));
    let paint = Paint::new(Style::Plain).glyphs(glyphs).width(width);
    let text = paint.fitted(&text, FRAME_WIDTH + 1);

    format!("\r{} {text}", frame(tick, glyphs))
}

/// The columns of standard error, where the spinner draws.
fn columns() -> Option<usize> {
    let size = rustix::termios::tcgetwinsize(std::io::stderr()).ok()?;
    (size.ws_col > 0).then(|| usize::from(size.ws_col))
}

fn spin(
    mut out: impl Write,
    draw: impl Fn(usize) -> String,
    first: Duration,
    stopped: &Receiver<()>,
) {
    let mut wait = first;
    let mut tick = 0;

    while stopped.recv_timeout(wait) == Err(RecvTimeoutError::Timeout) {
        out.write_all(draw(tick).as_bytes()).ok();
        out.flush().ok();
        tick += 1;
        wait = PACE;
    }

    if tick > 0 {
        out.write_all(CLEAR.as_bytes()).ok();
        out.flush().ok();
    }
}

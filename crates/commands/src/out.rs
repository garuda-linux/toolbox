//! What every command prints the same way: lists, `error:` lines with
//! their hint and the colour choice. [`Out`] carries the choices of one
//! run and the errors it keeps, so nothing of a run is process wide.

#[cfg(test)]
mod tests;
mod text;

use core::num::NonZeroUsize;
use core::time::Duration;
use std::borrow::Cow;
use std::fmt;
use std::io::{self, IsTerminal as _, Write};
use std::time::Instant;

use serde::Serialize;
use toolbox_cli::Exit;
use toolbox_cli::args::Read;
use toolbox_cli::output::{
    ColorEnv, ColorMode, GlyphEnv, Hints, Paint, Row, Stream, Style, json, style,
};

pub use self::text::{
    Said, error_object, facts_text, failure_text, joined_or_none, lost, lost_text, quoted,
    warning_object, warning_text,
};
use self::text::{Sink, said_text, shown, sink};
use crate::spinner::Spin;

pub struct Listing<'a> {
    pub title: &'a str,
    /// The count and what stands out, in the title's brackets.
    pub summary: Option<String>,
    /// Column names, for lists whose columns do not explain themselves.
    pub head: &'a [&'a str],
    pub rows: Vec<Row<'a>>,
    /// What to do next, under the list.
    pub hint: Option<Cow<'static, str>>,
}

/// What `--json` asks of errors. A change's JSON Lines win over a read's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Json {
    #[default]
    Off,
    /// `--json` on a change: standard output holds JSON Lines only,
    /// errors included.
    Lines,
    /// `--json` on a read: each error is kept for its JSON object,
    /// written once the exit code is known.
    Read,
}

/// `--color`, `--width`, `--quiet`, `--verbose`, `--json` and the signs
/// the environment asks for.
#[derive(Clone, Copy, Debug)]
pub struct OutputSettings {
    pub color: ColorMode,
    pub width: Option<NonZeroUsize>,
    pub quiet: bool,
    pub verbose: bool,
    pub json: Json,
    pub glyphs: GlyphEnv,
}

/// Where a command writes, with the choices it writes under.
pub struct Out<'w> {
    writer: &'w mut dyn Write,
    settings: OutputSettings,
    /// The errors of a read under `--json`, in the order they came.
    kept: Vec<Said>,
    /// The kind of the first write that failed. Later writes go on, so the
    /// command ends as it would and the run reports the loss once.
    failed: Option<io::ErrorKind>,
    /// When the command started its work, for the closing time of a change.
    begun: Instant,
    /// Standard error, or what a test reads it from.
    errors: Option<&'w mut dyn Write>,
}

/// What a run left once its output is flushed.
pub struct Ended {
    pub kept: Vec<Said>,
    pub failed: Option<io::ErrorKind>,
}

impl<'w> Out<'w> {
    pub fn new(writer: &'w mut dyn Write, settings: OutputSettings) -> Self {
        Self {
            writer,
            settings,
            kept: Vec::new(),
            failed: None,
            begun: Instant::now(),
            errors: None,
        }
    }

    /// Writes [`Out::say_errors`] to `errors` instead of standard error.
    #[cfg(test)]
    #[must_use = "returns the new value, the old one stays as it was"]
    pub fn with_errors(mut self, errors: &'w mut dyn Write) -> Self {
        self.errors = Some(errors);
        self
    }

    /// `text` on standard error as it is: the `error:` lines a run
    /// gathered, of [`say_error`] and of [`failure`].
    pub fn say_errors(&mut self, text: &str) {
        let bytes = text.as_bytes();
        self.errors
            .as_deref_mut()
            .map_or_else(
                || io::stderr().write_all(bytes),
                |errors| errors.write_all(bytes),
            )
            .ok();
    }

    /// Shadows [`Write::write_fmt`] so `write!(out, …)` needs no result
    /// handling at each call. The first error stays for the end of the
    /// run, where [`Out::finish`] hands it over.
    pub fn write_fmt(&mut self, arguments: fmt::Arguments<'_>) {
        let result = Write::write_fmt(self, arguments);
        self.keep(&result);
    }

    pub const fn settings(&self) -> OutputSettings {
        self.settings
    }

    pub const fn begun(&self) -> Instant {
        self.begun
    }

    /// Leaves `waited` out of the closing time of a change: a wait for the
    /// user, such as an editor, is no part of its work.
    pub fn left_out(&mut self, waited: Duration) {
        if let Some(later) = self.begun.checked_add(waited) {
            self.begun = later;
        }
    }

    pub const fn verbose(&self) -> bool {
        self.settings.verbose
    }

    pub fn spin(&self) -> Spin {
        if self.settings.quiet || !matches!(self.settings.json, Json::Off) {
            Spin::Hidden
        } else {
            Spin::Shown(self.settings.glyphs.glyphs(|| false))
        }
    }

    /// Colour as `--color` and the environment ask, never with `NO_COLOR`,
    /// `CLICOLOR=0` or `TERM=dumb` unless `--color=always` or a force variable.
    pub fn paint(&self) -> Paint {
        paint(self.settings)
    }

    /// The width of standard output: `--width`, else `COLUMNS` or the
    /// terminal's. A pipe has none.
    pub fn columns(&self) -> Option<NonZeroUsize> {
        columns(self.settings)
    }

    /// Flushes, then hands over the errors kept under `--json`, for
    /// [`kept_errors`] once the exit code is known, and the first write
    /// that failed.
    pub fn finish(mut self) -> Ended {
        let flushed = self.writer.flush();
        self.keep(&flushed);
        Ended {
            kept: self.kept,
            failed: self.failed,
        }
    }

    fn keep<T>(&mut self, result: &io::Result<T>) {
        if let Err(error) = result {
            self.failed.get_or_insert_with(|| error.kind());
        }
    }
}

impl Write for Out<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let result = self.writer.write(buf);
        self.keep(&result);
        result
    }

    fn flush(&mut self) -> io::Result<()> {
        let result = self.writer.flush();
        self.keep(&result);
        result
    }
}

/// One value as JSON for `--json`, else as the text `text` makes of it.
pub fn print_one<T>(
    read: Read,
    value: &T,
    out: &mut Out<'_>,
    text: impl FnOnce(Paint, &T) -> String,
) where
    T: Serialize,
{
    let shown = if read.json {
        json(value)
    } else {
        text(out.paint(), value)
    };

    write!(out, "{shown}");
}

/// Rows as JSON for `--json`, else as the [`Listing`] `show` makes.
pub fn print<T>(
    read: Read,
    rows: &[T],
    out: &mut Out<'_>,
    show: impl FnOnce(&[T]) -> Listing<'_>,
) -> Exit
where
    T: Serialize,
{
    if read.json {
        write!(out, "{}", json(&rows));
        return Exit::Success;
    }

    write_listing(show(rows), out)
}

pub fn write_listing(listing: Listing<'_>, out: &mut Out<'_>) -> Exit {
    let paint = out.paint();
    let summary = listing.summary.as_deref();
    write!(
        out,
        "{}",
        paint.list(listing.title, summary, listing.head, &listing.rows)
    );

    if let Some(hint) = listing.hint
        && !paint.is_quiet()
    {
        writeln!(out, "\n{}", paint.hint(&hint));
    }

    Exit::Success
}

/// [`Out::paint`] for `settings`, for text made before a writer exists.
pub fn paint(settings: OutputSettings) -> Paint {
    let hints = if settings.quiet {
        Hints::Hidden
    } else {
        Hints::Shown
    };

    Paint::new(style_on(settings.color, Stream::of(&io::stdout())))
        .width(columns(settings).map(NonZeroUsize::get))
        .hints(hints)
        .glyphs(settings.glyphs.glyphs(|| false))
}

fn columns(settings: OutputSettings) -> Option<NonZeroUsize> {
    let stdout = io::stdout();
    let terminal = stdout.is_terminal();
    settings
        .width
        .or_else(|| terminal.then(env_columns).flatten())
        .or_else(|| terminal.then(|| terminal_width(&stdout)).flatten())
}

/// The look on a stream that may be standard output or standard error.
pub fn style_on(color: ColorMode, stream: Stream) -> Style {
    style(color, ColorEnv::read(|key| std::env::var_os(key)), stream)
}

fn env_columns() -> Option<NonZeroUsize> {
    std::env::var("COLUMNS").ok()?.parse().ok()
}

fn terminal_width(stdout: &io::Stdout) -> Option<NonZeroUsize> {
    let size = rustix::termios::tcgetwinsize(stdout).ok()?;

    NonZeroUsize::new(usize::from(size.ws_col))
}

pub fn unavailable(what: &str, out: &mut Out<'_>) -> Exit {
    say_error(out, &format!("not available: {what}"));
    Exit::Unavailable
}

/// An `error:` line of the command's own, a second line of `text` its
/// hint. Any `--json` keeps it for its object alone, so standard output
/// holds the JSON and standard error nothing but objects. A change's
/// refusal before it runs is such an object too, never an `error` event.
pub fn say_error(out: &mut Out<'_>, text: &str) {
    match sink(out.settings.json) {
        Sink::Text => out.say_errors(&said_text(out.paint(), text)),
        Sink::Kept => out.kept.push(Said::new(text, None)),
    }
}

/// A note the command goes on after, in the form `settings` asks for.
/// A change's `--json` gets a JSON Lines `warning` on standard output, a
/// read's `--json` an object on standard error, else a `warning:` line on
/// standard error.
pub fn warn(settings: OutputSettings, text: &str) {
    let text = &shown(text);
    match settings.json {
        Json::Lines => {
            write!(io::stdout(), "{}", crate::apply::warning_line(text)).ok();
        }
        Json::Read => {
            write!(io::stderr(), "{}", warning_object(text)).ok();
        }
        Json::Off => {
            let paint = stderr_paint(settings.color);
            writeln!(io::stderr(), "{}", paint.warning(text)).ok();
        }
    }
}

/// [`warn`] with the words of a program in `raw`, which a terminal shows
/// with `--verbose` alone and the JSON note keeps whole.
pub fn warn_failure(settings: OutputSettings, what: &str, raw: &str) {
    if settings.json == Json::Off {
        let paint = stderr_paint(settings.color);
        write!(
            io::stderr(),
            "{}",
            warning_text(paint, what, raw, settings.verbose)
        )
        .ok();
    } else {
        let note = if raw.trim().is_empty() {
            what.to_owned()
        } else {
            format!("{what}: {raw}")
        };

        warn(settings, &note);
    }
}

/// Painted by whether standard error is a terminal, which standard output
/// may not be.
pub fn stderr_paint(color: ColorMode) -> Paint {
    Paint::new(style_on(color, Stream::of(&io::stderr())))
}

/// `error: …` and its `hint: …` line, painted for standard error, as a
/// start problem prints it before any command runs.
pub fn error_text(text: &str) -> String {
    said_text(stderr_paint(ColorMode::Auto), text)
}

/// `what` went wrong, as one line. A program's own words in `raw` follow
/// with `--verbose`, else a hint says how to see them. As with
/// [`say_error`], a read's `--json` keeps it for its object alone.
pub fn failure(out: &mut Out<'_>, what: &str, raw: Option<&str>) {
    match sink(out.settings.json) {
        Sink::Text => {
            let text = failure_text(out.paint(), what, raw, out.settings.verbose);
            out.say_errors(&text);
        }
        Sink::Kept => out.kept.push(Said::new(what, raw)),
    }
}

/// The objects of the errors kept under `--json`, one line each, for
/// standard error. `exit` is the code the command ends with.
pub fn kept_errors(kept: &[Said], exit: Exit) -> String {
    kept.iter().map(|said| error_object(said, exit)).collect()
}

//! Long text through a pager, as git does: lists and shows on a terminal
//! go through `$GARUDA_TOOLBOX_PAGER`, else `$PAGER`, else `/usr/bin/less -FRX`,
//! which quits at once when the text fits one screen and keeps colours.
//! The pager gets `LESS=FRX` and `LV=-c` when they are unset, so a bare
//! `PAGER=less` keeps the colours too.

#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::io::{self, BufWriter, IsTerminal as _, Write};
use std::process::{Child, ChildStdin, Stdio};

use tokio::runtime::Runtime;
use tokio::signal::unix::{Signal, SignalKind, signal};
use toolbox_cli::args::{Command, ConfigsCommand};
use toolbox_plan::Toggle;
use toolbox_plan::procedure::Program;

use crate::reads::{Reads, reads};

const OWN: &str = "GARUDA_TOOLBOX_PAGER";

const LESS: [&str; 2] = [Program::Less.path(), "-FRX"];

struct Pager {
    child: Child,
    /// Ctrl+C belongs to the pager while it runs, so the terminal is not
    /// handed back to the shell under it.
    _interrupt: Option<Signal>,
}

/// Standard output through the pager `argv`, started at the first write.
/// Until then the read before it keeps the default Ctrl+C. A pager that
/// does not start leaves the text on standard output.
pub struct Paged<'r> {
    argv: Vec<String>,
    runtime: &'r Runtime,
    started: Option<Started>,
}

struct Started {
    pager: Option<Pager>,
    writer: Box<dyn Write>,
    /// What went to the pager, printed directly when it failed.
    copy: Vec<u8>,
}

impl Pager {
    fn open(argv: &[String], runtime: &Runtime) -> Option<(Self, ChildStdin)> {
        let (program, words) = argv.split_first()?;
        let mut child = std::process::Command::new(program)
            .args(words)
            .envs(defaults(
                std::env::var_os("LESS").as_deref(),
                std::env::var_os("LV").as_deref(),
            ))
            .stdin(Stdio::piped())
            .spawn()
            .inspect_err(|error| tracing::info!("the pager {program} did not start: {error}"))
            .ok()?;

        let input = child.stdin.take()?;
        let interrupt = {
            let _entered = runtime.enter();
            signal(SignalKind::interrupt()).ok()
        };

        Some((
            Self {
                child,
                _interrupt: interrupt,
            },
            input,
        ))
    }

    /// Waits until the reader quits, whether it ended well. Its stdin must
    /// be closed first.
    fn wait(mut self) -> bool {
        self.child
            .wait()
            .inspect_err(|error| tracing::info!("the pager could not be waited for: {error}"))
            .is_ok_and(|status| status.success())
    }
}

impl<'r> Paged<'r> {
    pub const fn new(argv: Vec<String>, runtime: &'r Runtime) -> Self {
        Self {
            argv,
            runtime,
            started: None,
        }
    }

    /// Closes the pager's input, then waits until the reader quits. A
    /// pager that failed showed nothing, so the text goes to standard
    /// output.
    pub fn wait(self) {
        if let Some(text) = self.unshown() {
            io::stdout().write_all(&text).ok();
        }
    }

    fn unshown(self) -> Option<Vec<u8>> {
        let Started {
            pager: Some(pager),
            writer,
            copy,
        } = self.started?
        else {
            return None;
        };

        drop(writer);

        (!pager.wait()).then_some(copy)
    }

    fn started(&mut self) -> &mut Started {
        self.started
            .get_or_insert_with(|| match Pager::open(&self.argv, self.runtime) {
                Some((pager, input)) => Started {
                    pager: Some(pager),
                    writer: Box::new(BufWriter::new(input)),
                    copy: Vec::new(),
                },
                None => Started {
                    pager: None,
                    writer: Box::new(io::stdout()),
                    copy: Vec::new(),
                },
            })
    }
}

impl Write for Paged<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let started = self.started();
        let written = started.writer.write(buf);

        if started.pager.is_some() {
            let taken = |count: &usize| buf.get(..*count).unwrap_or(buf);
            started
                .copy
                .extend_from_slice(written.as_ref().map_or(buf, taken));
        }

        written
    }

    fn flush(&mut self) -> io::Result<()> {
        self.started
            .as_mut()
            .map_or(Ok(()), |started| started.writer.flush())
    }
}

/// The pager `command` should print through, `None` to print directly:
/// no terminal, `--no-pager` or a pager turned off.
pub fn wanted(command: &Command, no_pager: bool) -> Option<Vec<String>> {
    chosen(
        command,
        Toggle::from_on(!no_pager),
        io::stdout().is_terminal(),
        std::env::var_os(OWN).as_deref().map(text).as_deref(),
        std::env::var_os("PAGER").as_deref().map(text).as_deref(),
    )
}

pub fn chosen(
    command: &Command,
    wish: Toggle,
    terminal: bool,
    own: Option<&str>,
    pager: Option<&str>,
) -> Option<Vec<String>> {
    if !wish.is_on() || !terminal || !pages(command) {
        return None;
    }

    argv(own, pager)
}

/// The words of the first variable set, as argv without a shell. Empty or
/// `cat` turns the pager off.
pub fn argv(own: Option<&str>, pager: Option<&str>) -> Option<Vec<String>> {
    let words: Vec<String> = own.or(pager).map_or_else(
        || LESS.iter().map(|word| (*word).to_owned()).collect(),
        |value| value.split_whitespace().map(str::to_owned).collect(),
    );

    match words.as_slice() {
        [] => None,
        [only] if only == "cat" => None,
        _ => Some(words),
    }
}

/// The variables the pager gets when they are unset, as git sets them:
/// `$PAGER` may name a bare `less` or `lv`, and the output keeps its
/// colours on a terminal.
pub fn defaults(less: Option<&OsStr>, lv: Option<&OsStr>) -> Vec<(&'static str, &'static str)> {
    [("LESS", "FRX", less), ("LV", "-c", lv)]
        .into_iter()
        .filter(|(_, _, set)| set.is_none())
        .map(|(name, value, _)| (name, value))
        .collect()
}

/// A variable's text. A value that is no text is set but unusable, so it
/// turns the pager off rather than falling back.
pub fn text(raw: &OsStr) -> String {
    raw.to_str().map(str::to_owned).unwrap_or_default()
}

/// Whether `command` prints text worth paging: a list or a show. Never
/// JSON, a question, a plan or a program's running output.
pub const fn pages(command: &Command) -> bool {
    // `status --watch` redraws the screen, which a pager would hold back,
    // and `doctor` prints as `status` does.
    if matches!(command, Command::Status(_) | Command::Doctor(_)) {
        return false;
    }

    matches!(command, Command::Configs(ConfigsCommand::Show(_)))
        || matches!(reads(command), Some(Reads::Text))
}

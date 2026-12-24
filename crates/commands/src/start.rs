//! Errors before a command runs: clap's and those of the window's start
//! options. When parsing failed there are no parsed arguments, so
//! `--json` and `-q` are looked for in the raw ones.

#[cfg(test)]
mod tests;

use core::fmt;
use std::ffi::OsStr;
use std::io::{self, Write};
use std::os::fd::AsFd;

use clap::error::{ContextKind, ContextValue, ErrorKind};
use rustix::fs::{OFlags, fcntl_getfl, fstat, major, minor};
use toolbox_cli::Exit;
use toolbox_cli::args::{Cli, Command, Confirm, Group, QueueCommand};
use toolbox_cli::output::{ColorMode, Stream, Style};
use toolbox_plan::Shown;

use crate::out::{
    Json, OutputSettings, Said, error_object, error_text, failure_text, lost_text, stderr_paint,
    style_on,
};
use crate::window::OpeningError;
use crate::written::finished;
use crate::{Options, reads};

pub const CLOSED: &str = "standard output is closed";

/// How the raw arguments ask for an error: `--json` before `-q`, as the
/// commands do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Json,
    Text,
    /// `-q`, without the hint.
    Quiet,
}

/// A problem before a command or the window runs, such as the `HOME`
/// check or the log file, in the form a command's `--json` asks for.
#[derive(Clone, Copy, Debug)]
pub struct Early(OutputSettings);

impl From<&Cli> for Options {
    fn from(cli: &Cli) -> Self {
        Self {
            verbose: cli.verbose,
            no_pager: cli.no_pager,
            color: cli.color,
            width: cli.width,
            quiet: cli.quiet,
        }
    }
}

impl Early {
    pub fn new(command: Option<&Command>, options: Options) -> Self {
        Self(crate::output_settings(
            options,
            command.map_or(Json::Off, asked),
        ))
    }

    pub fn warn(self, text: &str) {
        crate::out::warn(self.0, text);
    }

    /// For a problem of the log, which comes on any thread at any time.
    pub fn log_problem(self, text: &str) {
        crate::log_notes::tell(self.0, text);
    }

    pub fn refuse(self, text: &str, exit: Exit) -> Exit {
        write!(io::stderr(), "{}", self.refusal(text, exit)).ok();
        exit
    }

    fn refusal(self, text: &str, exit: Exit) -> String {
        match self.0.json {
            Json::Lines | Json::Read => error_object(&Said::new(text, None), exit),
            Json::Off => failure_text(stderr_paint(self.0.color), text, None, false),
        }
    }
}

fn shape<I, S>(args: I) -> Shape
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let words: Vec<S> = args
        .into_iter()
        .take_while(|arg| arg.as_ref() != OsStr::new("--"))
        .collect();

    let has = |flag: &str| words.iter().any(|arg| arg.as_ref() == OsStr::new(flag));

    if has("--json") {
        Shape::Json
    } else if has("-q") || has("--quiet") {
        Shape::Quiet
    } else {
        Shape::Text
    }
}

/// What `--json` asks of `command`. A change that would have to ask
/// under `--json` ends here, before anything asks, a password included.
pub fn json(command: &Command) -> Result<Json, Exit> {
    if command.confirm().is_some_and(Confirm::cannot_ask) {
        return Err(crate::apply::cannot_ask());
    }

    Ok(asked(command))
}

/// What `--json` asks of the output of `command`, also of a change that
/// cannot ask.
fn asked(command: &Command) -> Json {
    if command.confirm().is_some_and(|confirm| confirm.json) {
        Json::Lines
    } else if reads::json_read(command) || queues_json(command) {
        Json::Read
    } else {
        Json::Off
    }
}

/// Whether `--json` stands in the change of `queue add`, which is refused
/// there. The refusal is its error object, and no spinner shows before it.
fn queues_json(command: &Command) -> bool {
    matches!(command, Command::Queue(Group(QueueCommand::Add(add))) if shape(&add.change) == Shape::Json)
}

/// Whether standard output was closed with `>&-`. Rust's start opens
/// `/dev/null` for reading and writing on a closed standard output, which
/// then takes what is written without an error. A shell's `>/dev/null`
/// opens it for writing alone.
pub fn stdout_closed() -> bool {
    closed(io::stdout())
}

fn closed(fd: impl AsFd) -> bool {
    const NULL: (u32, u32) = (1, 3);

    let read_write = fcntl_getfl(&fd).is_ok_and(|flags| flags & OFlags::RWMODE == OFlags::RDWR);
    let null = fstat(&fd).is_ok_and(|stat| (major(stat.st_rdev), minor(stat.st_rdev)) == NULL);

    read_write && null
}

/// A start that names a page or an action the window cannot open: the
/// message on standard error, a second line its hint, as clap prints its
/// own. Under `--json` it is the error object a read prints.
pub fn refused_start(error: &OpeningError) -> Exit {
    let shape = shape(std::env::args_os().skip(1));
    write!(
        io::stderr(),
        "{}",
        start_text(&error.to_string(), shape, error.exit())
    )
    .ok();
    error.exit()
}

/// clap's error. Help and the version print on standard output.
///
/// A wrong argument is an `error:` line and a `hint:` line as the app's own
/// errors are, under `--json` the error object with code 2.
pub fn parse_failed(mut error: clap::Error) -> Exit {
    escape_values(&mut error);
    let rendered = error.render();

    if on_stdout(&error) {
        if stdout_closed() {
            return said_lost(&CLOSED);
        }

        let stdout = io::stdout();
        let text = match style_on(ColorMode::Auto, Stream::of(&stdout)) {
            Style::Color => rendered.ansi().to_string(),
            Style::Plain => rendered.to_string(),
        };

        return printed(&text, &mut stdout.lock());
    }

    let rendered = rendered.to_string();
    let shown = match shape(std::env::args_os().skip(1)) {
        Shape::Json => error_object(&clap_said(&rendered), Exit::Usage),
        shape @ (Shape::Text | Shape::Quiet) => {
            start_text(&clap_text(&rendered), shape, Exit::Usage)
        }
    };

    write!(io::stderr(), "{shown}").ok();
    Exit::Usage
}

/// Help and the version, and the help of a group named without one of its
/// commands, which is asked for as much as `--help` is.
fn on_stdout(error: &clap::Error) -> bool {
    !error.use_stderr() || error.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
}

/// `text` written as a command's output is, so a full disk or a closed
/// standard output ends with an error.
fn printed(text: &str, writer: &mut dyn Write) -> Exit {
    let written = writer
        .write_all(text.as_bytes())
        .and_then(|()| writer.flush());

    finished(Exit::Success, written.err().map(|error| error.kind()))
        .unwrap_or_else(|kind| said_lost(&kind))
}

fn said_lost(reason: &dyn fmt::Display) -> Exit {
    write!(io::stderr(), "{}", error_text(&lost_text(reason))).ok();
    Exit::Failure
}

/// The user's words in clap's error with their control characters spelled
/// out and cut, so a line break cannot forge a `hint:` line and a megabyte
/// of argument is not echoed. clap's own text, such as the options a
/// command needs, stays whole.
fn escape_values(error: &mut clap::Error) {
    let shown = |text: &String| Shown::new(text).to_string();
    let error_kind = error.kind();
    let escaped: Vec<(ContextKind, ContextValue)> = error
        .context()
        .filter(|&(kind, _)| typed(error_kind, kind))
        .filter_map(|(kind, value)| match value {
            ContextValue::String(text) => Some((kind, ContextValue::String(shown(text)))),
            ContextValue::Strings(texts) => Some((
                kind,
                ContextValue::Strings(texts.iter().map(shown).collect()),
            )),
            ContextValue::None
            | ContextValue::Bool(_)
            | ContextValue::StyledStr(_)
            | ContextValue::StyledStrs(_)
            | ContextValue::Number(_)
            | _ => None,
        })
        .collect();

    for (kind, value) in escaped {
        error.insert(kind, value);
    }
}

/// Whether clap filled `context` with words of the command line rather
/// than its own names of arguments and commands.
fn typed(error: ErrorKind, context: ContextKind) -> bool {
    context == ContextKind::InvalidValue
        || (context, error) == (ContextKind::InvalidSubcommand, ErrorKind::InvalidSubcommand)
        || (context, error) == (ContextKind::InvalidArg, ErrorKind::UnknownArgument)
}

fn start_text(message: &str, shape: Shape, exit: Exit) -> String {
    match shape {
        Shape::Json => error_object(&Said::new(message, None), exit),
        Shape::Text => error_text(message),
        Shape::Quiet => error_text(message.lines().next().unwrap_or(message)),
    }
}

/// Under `--json` the hint is one tip, the last of clap's, which names the
/// closest value where there is one.
fn clap_said(rendered: &str) -> Said {
    let text = clap_text(rendered);
    let one_tip = text.split_once('\n').map(|(message, hints)| {
        let last = hints.rsplit('\n').next().unwrap_or(hints);
        format!("{message}\n{last}")
    });

    Said::new(one_tip.as_deref().unwrap_or(&text), None)
}

/// clap's error in the app's words, the listed arguments joined to the
/// message. Without a `tip:` that helps or a bracketed value the hint is
/// the command's `--help`.
fn clap_text(rendered: &str) -> String {
    let mut lines = rendered.lines();
    let first = lines.next().unwrap_or_default();
    let mut message = first.strip_prefix("error: ").unwrap_or(first).to_owned();
    let mut listed: Vec<&str> = Vec::new();
    let mut hints: Vec<&str> = Vec::new();
    let mut command: Option<String> = None;

    for line in lines {
        let trimmed = line.trim();
        if let Some(usage) = line.strip_prefix("Usage: ") {
            command = Some(command_of(usage));
        } else if let Some(tip) = trimmed.strip_prefix("tip: ") {
            if !quotes_own_option(tip) {
                hints.push(tip);
            }
        } else if let Some(values) = trimmed
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            hints.push(values);
        } else if command.is_none() && line.starts_with(' ') && !trimmed.is_empty() {
            listed.push(trimmed);
        } else {
            // A blank line, the second line of a usage, and the closing
            // pointer to `--help`, which the hint replaces.
        }
    }

    if !listed.is_empty() {
        message = format!("{message} {}", listed.join(", "));
    }

    let help = command.map(|command| format!("{command} --help"));
    match (hints.is_empty(), help) {
        (false, _) => format!("{message}\n{}", hints.join("\n")),
        (true, Some(help)) => format!("{message}\n{help}"),
        (true, None) => message,
    }
}

/// Whether `tip` is clap's advice to quote an option another command has,
/// such as `--dry-run`. Whoever typed it there meant the option.
fn quotes_own_option(tip: &str) -> bool {
    let Some((option, _)) = tip
        .strip_prefix("to pass '")
        .and_then(|rest| rest.split_once("' as a value"))
    else {
        return false;
    };

    // The built tree also holds `--help` and the options of every command.
    let mut cli = toolbox_cli::command();
    cli.build();
    has_option(&cli, option)
}

fn has_option(command: &clap::Command, option: &str) -> bool {
    let named = |arg: &clap::Arg| {
        let long = arg
            .get_long_and_visible_aliases()
            .zip(option.strip_prefix("--"))
            .is_some_and(|(names, typed)| names.contains(&typed));

        long || arg
            .get_short()
            .is_some_and(|short| option == format!("-{short}"))
    };

    command.get_arguments().any(named)
        || command
            .get_subcommands()
            .any(|subcommand| has_option(subcommand, option))
}

/// `garuda-toolbox toggle on` of `garuda-toolbox toggle on <ID>`.
fn command_of(usage: &str) -> String {
    usage
        .split_whitespace()
        .take_while(|word| !word.starts_with(['[', '<', '-']))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A shell hook asking for completions gets them and nothing else: no
/// log, no root check, no window. `None` when no hook asked.
pub fn complete() -> Option<Exit> {
    match toolbox_cli::complete::run(crate::names_of) {
        Ok(true) => Some(Exit::Success),
        Ok(false) => None,
        Err(error) => {
            let (text, exit) = completion_failed(&error);
            write!(io::stderr(), "{text}").ok();
            Some(exit)
        }
    }
}

/// clap's message as one `error:` line. A write that failed is the
/// output's loss, the rest a request it cannot answer.
fn completion_failed(error: &clap::Error) -> (String, Exit) {
    let message = error.to_string();
    let message = message.trim_end();
    let text = error_text(message.strip_prefix("error: ").unwrap_or(message));

    if error.kind() == ErrorKind::Io {
        (text, Exit::Failure)
    } else {
        (text, Exit::Usage)
    }
}

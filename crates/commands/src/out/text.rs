//! The words of an error, as text, as a JSON line or as a kept object.

use core::cmp::Reverse;
use core::fmt::{self, Write as _};
use std::io::{self, Write as _};

use serde::Serialize;
use toolbox_cli::Exit;
use toolbox_cli::output::{Paint, json_line};
use toolbox_plan::{Shown, ShownChar};
use toolbox_text::joined;

use super::{Json, OutputSettings, error_text};

/// One error as a read's JSON gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Said {
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
    /// The program's own words.
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

impl Said {
    /// The error of `text`, a second line its hint, with the program's own
    /// words in `detail`.
    pub fn new(text: &str, detail: Option<&str>) -> Self {
        let text = shown(text);
        let text = text.as_str();
        let (message, hint) = text
            .split_once('\n')
            .map_or((text, None), |(message, hint)| (message, Some(hint)));

        Self {
            message: message.to_owned(),
            hint: hint.map(str::to_owned),
            detail: detail
                .filter(|detail| !detail.trim().is_empty())
                .map(str::to_owned),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sink {
    /// `error:` and `hint:` lines on standard error.
    Text,
    /// Kept for the JSON object on standard error.
    Kept,
}

/// `text` as an `error:` line, a second line of it as a `hint:` line.
pub fn said_text(paint: Paint, text: &str) -> String {
    failure_text(paint, text, None, false)
}

/// `items` joined by commas, `none` without any.
pub fn joined_or_none<T>(items: &[T]) -> String
where
    T: AsRef<str>,
{
    if items.is_empty() {
        "none".to_owned()
    } else {
        joined(items)
    }
}

/// `items` in backticks, joined by commas.
pub fn quoted(items: impl IntoIterator<Item: fmt::Display>) -> String {
    let items: Vec<String> = items.into_iter().map(|item| format!("`{item}`")).collect();
    items.join(", ")
}

/// [`Paint::facts`] of values made for the text.
pub fn facts_text(paint: Paint, title: &str, facts: &[(&str, String)]) -> String {
    let facts: Vec<(&str, &str)> = facts
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();

    paint.facts(title, &facts)
}

/// Where an error of the command's own goes. A change's `error` lines
/// come from its plan's run alone.
pub const fn sink(json: Json) -> Sink {
    match json {
        Json::Lines | Json::Read => Sink::Kept,
        Json::Off => Sink::Text,
    }
}

/// `{"schema": 1, "error": {...}}` with the exit code as `code` and its
/// name as `reason`.
pub fn error_object(said: &Said, exit: Exit) -> String {
    #[derive(Serialize)]
    struct Coded<'a> {
        #[serde(flatten)]
        said: &'a Said,
        code: u8,
        reason: &'static str,
    }

    #[derive(Serialize)]
    struct Object<'a> {
        error: Coded<'a>,
    }

    json_line(&Object {
        error: Coded {
            said,
            code: exit.code(),
            reason: exit.reason(),
        },
    })
}

/// `{"schema": 1, "warning": {"message": ...}}`, a note of a read's
/// `--json` on standard error beside the kept errors.
pub fn warning_object(message: &str) -> String {
    #[derive(Serialize)]
    struct Note<'a> {
        message: &'a str,
    }

    #[derive(Serialize)]
    struct Object<'a> {
        warning: Note<'a>,
    }

    json_line(&Object {
        warning: Note { message },
    })
}

/// `what` as an `error:` line, each further line of it a `hint:` line, and
/// the program's own words in `raw` with `--verbose`.
pub fn failure_text(paint: Paint, what: &str, raw: Option<&str>, verbose: bool) -> String {
    with_raw(paint, Paint::error, what, raw, verbose)
}

/// [`failure_text`] for a problem the command goes on past, its first line
/// a `warning:` line.
pub fn warning_text(paint: Paint, what: &str, raw: &str, verbose: bool) -> String {
    with_raw(paint, Paint::warning, what, Some(raw), verbose)
}

fn with_raw(
    paint: Paint,
    head: fn(Paint, &str) -> String,
    what: &str,
    raw: Option<&str>,
    verbose: bool,
) -> String {
    let what = shown(what);
    let what = what.as_str();
    let (first, hint) = what
        .split_once('\n')
        .map_or((what, None), |(first, hint)| (first, Some(hint)));

    let mut text = format!("{}\n", head(paint, first));
    let raw = raw.filter(|raw| !raw.trim().is_empty());

    let hints = hint.into_iter().flat_map(str::lines).chain(
        (raw.is_some() && !verbose).then_some("add --verbose to see the program's own words"),
    );

    for line in hints.map(|words| paint.hint(words)) {
        if !line.is_empty() {
            text.push_str(&line);
            text.push('\n');
        }
    }

    if let Some(raw) = raw
        && verbose
    {
        text.push_str(&paint.detail(&toolbox_text::OutsideText::keep_lines(raw)));
    }

    text
}

/// `text` as an error, a hint or a warning may show it. Commands put the
/// words of the command line into their messages, which must not steer
/// the terminal, add a line that reads as a `hint:` of the program's own
/// or fill the screen.
pub(super) fn shown(text: &str) -> String {
    let typed: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|word| word.to_string_lossy().into_owned())
        .collect();

    echoed(text, &typed)
}

/// `text` with each of the `typed` words that holds a hidden character or
/// is too long spelled out and cut, the longest first. Any other hidden
/// character but a line break is spelled out too, as a message may quote
/// a word in another form than it was typed.
pub(super) fn echoed(text: &str, typed: &[String]) -> String {
    let mut steering: Vec<&String> = typed
        .iter()
        .filter(|word| word.chars().any(toolbox_text::is_hidden) || Shown::new(word).is_cut())
        .collect();

    steering.sort_by_key(|word| Reverse(word.len()));
    let text = steering.into_iter().fold(text.to_owned(), |text, word| {
        text.replace(word.as_str(), &Shown::new(word).to_string())
    });

    let mut shown = String::with_capacity(text.len());
    for character in text.chars() {
        if character != '\n' && toolbox_text::is_hidden(character) {
            write!(shown, "{}", ShownChar(character)).ok();
        } else {
            shown.push(character);
        }
    }

    shown
}

/// Output that never reached its reader, as one `error:` line on standard
/// error, or under any `--json` as an object for the end.
pub fn lost(
    settings: OutputSettings,
    reason: &dyn fmt::Display,
    hint: Option<&str>,
) -> Option<Said> {
    let text = lost_text(reason);
    let text = match hint {
        Some(hint) => format!("{text}\n{hint}"),
        None => text,
    };

    match sink(settings.json) {
        Sink::Kept => Some(Said::new(&text, None)),
        Sink::Text => {
            write!(io::stderr(), "{}", error_text(&text)).ok();
            None
        }
    }
}

pub fn lost_text(reason: &dyn fmt::Display) -> String {
    format!("the output was lost: {reason}")
}

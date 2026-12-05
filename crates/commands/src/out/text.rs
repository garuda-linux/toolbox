//! The words of an error, as text, as a JSON line or as a kept object.

use serde::Serialize;
use toolbox_cli::Exit;
use toolbox_cli::output::{Paint, json_line};

use super::Json;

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
    /// A change's JSON Lines on standard output.
    Line,
    /// `error:` and `hint:` lines on standard error.
    Text,
    /// Kept for a read's JSON object on standard error.
    Kept,
}

/// `text` as an `error:` line, a second line of it as a `hint:` line.
pub fn said_text(paint: Paint, text: &str) -> String {
    failure_text(paint, text, "", false)
}

/// Where an error goes.
pub const fn sink(json: Json) -> Sink {
    match json {
        Json::Lines => Sink::Line,
        Json::Read => Sink::Kept,
        Json::Off => Sink::Text,
    }
}

pub(super) const fn lost_sink(json: Json) -> Sink {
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

pub(super) fn failed_text(
    paint: Paint,
    what: &str,
    raw: &str,
    verbose: bool,
    json: bool,
) -> String {
    if json {
        return crate::apply::error_line(what, Some(raw));
    }

    failure_text(paint, what, raw, verbose)
}

/// `what` as an `error:` line, each further line of it a `hint:` line, and
/// the program's own words in `raw` with `--verbose`.
pub fn failure_text(paint: Paint, what: &str, raw: &str, verbose: bool) -> String {
    let (error, hint) = what
        .split_once('\n')
        .map_or((what, None), |(error, hint)| (error, Some(hint)));

    let mut text = format!("{}\n", paint.error(error));
    let shown = !raw.trim().is_empty();

    let hints = hint
        .into_iter()
        .flat_map(str::lines)
        .chain((shown && !verbose).then_some("add --verbose to see the program's own words"));

    for line in hints.map(|words| paint.hint(words)) {
        if !line.is_empty() {
            text.push_str(&line);
            text.push('\n');
        }
    }

    if shown && verbose {
        text.push_str(&paint.detail(&toolbox_text::OutsideText::keep_lines(raw)));
    }

    text
}

//! How a run reads: text for a person, or JSON Lines for a script.

use toolbox_services::apply::Report;

use super::events::{Events, warning};
use super::show::Show;

pub enum Look {
    Text(Box<Show>),
    Json(Box<Events>),
}

impl Look {
    pub fn report(&mut self, report: &Report) -> String {
        match self {
            Self::Text(show) => show.report(report),
            Self::Json(events) => events.report(report),
        }
    }

    /// A note of the command line for standard error, a `warning` line under
    /// JSON Lines.
    pub fn note(&mut self, text: &str) -> String {
        match self {
            Self::Text(show) => show.note(text),
            Self::Json(_) => warning(text),
        }
    }

    /// A pause in the output. JSON Lines leave nobody to answer a question.
    pub fn idle(&mut self) -> String {
        match self {
            Self::Text(show) => show.idle(),
            Self::Json(_) => String::new(),
        }
    }

    /// The `error:` lines of the last report, for standard error.
    pub fn take_errors(&mut self) -> String {
        match self {
            Self::Text(show) => show.take_errors(),
            Self::Json(_) => String::new(),
        }
    }

    /// The stream ended. Text shows what it held back, JSON Lines said all.
    pub fn end(&mut self) -> String {
        match self {
            Self::Text(show) => show.end(),
            Self::Json(_) => String::new(),
        }
    }

    /// The terminal is `columns` wide now.
    pub const fn resize(&mut self, columns: usize) {
        if let Self::Text(show) = self {
            show.resize(columns);
        }
    }

    pub const fn stop(&mut self) {
        match self {
            Self::Text(show) => show.stop(),
            Self::Json(events) => events.stop(),
        }
    }
}

//! Output counts even when the program exits with an error, because tools
//! like garuda-health report findings through their exit code.

use core::fmt::Write as _;

use super::{Collector, Failure};

const ESCAPE: char = '\u{1b}';

const RESET: &str = "\u{1b}[0m";

const CUT_NOTE: &str = "[The start of this output was left out, only its end is shown.]";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ran {
    /// The page shows the colour codes, the plain report leaves them out.
    pub output: String,
    pub errors: String,
    /// `None` when a signal ended the program.
    pub code: Option<i32>,
    pub truncated: bool,
}

/// The same four codes the app shows wherever a password dialog can fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr)]
#[strum(serialize_all = "kebab-case", const_into_str)]
pub enum Refusal {
    Dismissed,
    Denied,
    NoAgent,
    /// The helper is not where pkexec looks for it.
    HelperMissing,
}

impl Refusal {
    pub const fn code(self) -> &'static str {
        self.into_str()
    }

    pub(crate) const fn report_note(self) -> &'static str {
        match self {
            Self::Dismissed => "Not collected: the password dialog was dismissed.",
            Self::Denied => "Not collected: root rights were not given.",
            Self::NoAgent => "Not collected: no password dialog could appear.",
            Self::HelperMissing => "Not collected: the helper is not installed.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attempt {
    Ran(Ran),
    Missing,
    Refused(Refusal),
    Failed(Failure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Report(String),
    Unavailable,
    Refused(Refusal),
    Failed(Failure),
}

impl Ran {
    pub fn succeeded(&self) -> bool {
        self.code == Some(0)
    }

    fn closed(&self) -> Self {
        Self {
            output: closed(&self.output),
            errors: closed(&self.errors),
            code: self.code,
            truncated: self.truncated,
        }
    }

    fn exit_note(&self) -> String {
        self.code.map_or_else(
            || "Ended by a signal.".to_owned(),
            |code| format!("Exit code: {code}"),
        )
    }

    fn exit_failure(&self) -> Failure {
        self.code.map_or(Failure::Signal, Failure::ExitCode)
    }
}

pub fn outcome(attempts: &[Attempt]) -> Outcome {
    let mut merged: Option<Ran> = None;
    let mut cause: Option<Failure> = None;

    for attempt in attempts {
        match (attempt, merged.as_mut()) {
            (Attempt::Ran(ran), None) => merged = Some(ran.closed()),
            (Attempt::Ran(ran), Some(sum)) => {
                end_line(&mut sum.output);
                sum.output.push('\n');
                sum.output.push_str(&closed(&ran.output));
                sum.errors.push_str(&closed(&ran.errors));
                sum.code = ran.code;
                sum.truncated |= ran.truncated;
            }
            (Attempt::Missing, None) => return Outcome::Unavailable,
            (Attempt::Refused(refusal), None) => return Outcome::Refused(*refusal),
            (Attempt::Failed(reason), None) => return Outcome::Failed(reason.clone()),
            // What ran before still counts. The rest shows as an error.
            (Attempt::Missing, Some(sum)) => {
                fail(sum, &mut cause, Failure::NotInstalled);
            }
            (Attempt::Refused(refusal), Some(sum)) => {
                fail(sum, &mut cause, Failure::Refused(*refusal));
            }
            (Attempt::Failed(reason), Some(sum)) => fail(sum, &mut cause, reason.clone()),
        }
    }

    merged.map_or(Outcome::Failed(Failure::NoProgramRan), |ran| {
        render(ran, cause)
    })
}

pub fn full_report(parts: &[(Collector, Outcome)]) -> String {
    let mut report = String::new();

    // Writing to a string cannot fail.
    for (collector, outcome) in parts {
        let name = collector.into_str();
        writeln!(report, "### {name} ###").ok();

        match outcome {
            Outcome::Report(text) => report.push_str(text),
            Outcome::Unavailable => report.push_str("Not available on this system."),
            Outcome::Refused(refusal) => report.push_str(refusal.report_note()),
            Outcome::Failed(reason) => {
                write!(report, "Failed: {reason}").ok();
            }
        }

        end_line(&mut report);
        write!(report, "### END {name} ###\n\n").ok();
    }

    report
}

/// The cut is at the last line matching `PACMAN.*pacman`, such as
/// `[PACMAN] Running 'pacman -Syu'`. Without one the whole text stays.
pub fn since_last_pacman_run(log: &str) -> (&str, bool) {
    let mut start = None;
    let mut offset = 0_usize;

    for line in log.split_inclusive('\n') {
        let is_run = line
            .split_once("PACMAN")
            .is_some_and(|(_, rest)| rest.contains("pacman"));

        if is_run {
            start = Some(offset);
        }

        offset = offset.saturating_add(line.len());
    }

    start
        .and_then(|start| log.get(start..))
        .map_or((log, false), |part| (part, true))
}

/// The first note is the cause the window shows when nothing was printed,
/// the report keeps every note in its errors.
fn fail(ran: &mut Ran, cause: &mut Option<Failure>, reason: Failure) {
    end_line(&mut ran.errors);
    ran.errors.push_str(&reason.to_string());
    ran.code = ran.code.filter(|code| *code != 0_i32).or(Some(1_i32));
    if cause.is_none() {
        *cause = Some(reason);
    }
}

fn render(ran: Ran, cause: Option<Failure>) -> Outcome {
    if ran.succeeded() {
        return Outcome::Report(with_cut_note(ran.truncated, ran.output));
    }

    let errors = ran.errors.trim();

    if ran.output.trim().is_empty() {
        let shown = cause.unwrap_or_else(|| {
            if errors.is_empty() {
                ran.exit_failure()
            } else {
                Failure::Stderr(errors.to_owned())
            }
        });

        return Outcome::Failed(shown);
    }

    let mut text = format!("{}\n\n", ran.output.trim_end());

    if !errors.is_empty() {
        text.push_str(errors);
        text.push('\n');
    }

    text.push_str(&ran.exit_note());
    text.push('\n');
    Outcome::Report(with_cut_note(ran.truncated, text))
}

fn with_cut_note(truncated: bool, text: String) -> String {
    if truncated {
        format!("{CUT_NOTE}\n{text}")
    } else {
        text
    }
}

fn end_line(text: &mut String) {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
}

/// Closes an open colour code, else the next note or heading takes its colour.
fn closed(text: &str) -> String {
    if !text.contains(ESCAPE) {
        return text.to_owned();
    }

    let body = text.trim_end();
    let blanks = text.get(body.len()..).unwrap_or_default();

    format!("{body}{RESET}{blanks}")
}

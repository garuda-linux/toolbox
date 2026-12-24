//! The closing line of a run, the note of a stop, and the error of one
//! that did not finish.

use core::fmt::Write as _;

use toolbox_cli::output::INDENT;
use toolbox_plan::protocol::Failure;

use super::super::elapsed::elapsed;
use super::super::said::{LOCK_HINT, OTHERS_RUN};
use super::super::{headline, steps};
use super::Show;
use super::cut::Cut;

impl Show {
    /// A warning on standard error now. Standard output gets the end of a
    /// line its last output left open. On a terminal an empty line holds
    /// the `^C` it echoed, which goes, so the warning starts a clean line.
    pub fn note(&mut self, text: &str) -> String {
        let apart = self.apart();
        self.errors.push_str(apart);
        self.errors.push_str(&self.paint.warning(text));
        self.errors.push('\n');

        let closed = self.gutter.close();
        if closed.is_empty() && self.width.is_some() {
            "\r\u{1b}[K".to_owned()
        } else {
            closed
        }
    }

    /// The helper waits for another one, said as the wait for `run.lock` is.
    pub(super) fn others_run(&mut self) -> String {
        let apart = self.apart();
        self.errors.push_str(apart);
        self.errors.push_str(OTHERS_RUN);
        self.errors.push('\n');
        String::new()
    }

    pub(super) fn result(&mut self, succeeded: bool) -> String {
        let total = self
            .started
            .take()
            .map(|start| elapsed(self.prepared + (self.clock)().saturating_duration_since(start)));

        let count = self.steps.len();
        let mut text = String::new();
        let closing = if succeeded {
            let summary = total.map_or_else(
                || steps(count),
                |total| format!("{} in {total}", steps(count)),
            );

            headline(self.paint, self.done, &summary)
        } else if self.stopped {
            let not_run: Vec<&'static str> = self
                .steps
                .iter()
                .filter(|planned| !planned.ended)
                .map(|planned| planned.label)
                .collect();

            for label in not_run {
                text.push_str(&self.line(&self.aside(label, "not run")));
            }

            headline(self.paint, "Cancelled", &self.share())
        } else {
            headline(self.paint, "Not finished", &self.share())
        };

        let apart = if self.printed { "\n" } else { "" };
        text.push_str(&self.line(&format!("{apart}{closing}")));

        if !succeeded && !self.stopped {
            let error = self.failed_error();
            self.error(&error);
        }

        let held = core::mem::take(&mut self.held);
        self.errors.push_str(&held);

        text
    }

    /// The `error:` and `hint:` lines of a run that did not finish, unless
    /// a problem said why already. The last lines of a failed step go
    /// under its error when standard output is not the terminal, in place
    /// of the hint that points above.
    fn failed_error(&self) -> String {
        match self.failure {
            Some((label, cause)) => {
                let mut error = self.paint.error(&format!("{label} failed{}", why(cause)));
                let copied: Vec<&str> = self.cut.iter().flat_map(Cut::kept).collect();
                if copied.is_empty() {
                    let hint = self.paint.hint("the step's last lines above say why");
                    error = with_hint(error, &hint);
                }

                for line in copied {
                    write!(error, "\n{INDENT}{line}").ok();
                }

                if self.locked.seen() {
                    error = with_hint(error, &self.paint.hint(LOCK_HINT));
                }

                error
            }
            None if self.said_error => String::new(),
            None => self.paint.error("the change did not finish"),
        }
    }

    /// `2 of 3 steps`: how many ended well.
    fn share(&self) -> String {
        format!("{} of {}", self.succeeded, steps(self.steps.len()))
    }
}

fn why(cause: Failure) -> String {
    match cause {
        Failure::ExitCode { code } => format!(" with exit code {code}"),
        Failure::Signal { signal } => format!(", stopped by signal {signal}"),
        Failure::Unknown => String::new(),
    }
}

pub(super) fn with_hint(error: String, hint: &str) -> String {
    if hint.is_empty() {
        error
    } else {
        format!("{error}\n{hint}")
    }
}

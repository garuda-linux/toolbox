//! `garuda-toolbox diagnostics`: the page's collectors and upload, the
//! report on standard output.

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};

use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::args::Command;
use toolbox_cli::confirm::{Asking, Prompt};
use toolbox_privatebin::Transport;
use toolbox_services::diagnostics::page::{Page, State};
use toolbox_services::diagnostics::service::{self, DiagnosticsNote, DiagnosticsSink, Request};
use toolbox_services::share::{ShareNote, Upload, UploadProblem};
use toolbox_state::diagnostics::{Collector, Failure, HelperFault, Outcome, Refusal, Selection};
use toolbox_system::DiagnosticSource;

use crate::interrupt::{self, Ask};
use crate::out::{Out, Said, error_object, failure, say_error, unavailable, warn};

struct Notes(Sender<DiagnosticsNote>);

impl DiagnosticsSink for Notes {
    fn note(&self, note: DiagnosticsNote) {
        // The command stopped listening: nothing is left to tell.
        self.0.send(note).ok();
    }
}

/// Whether the report goes out once it is printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Share {
    Skip,
    /// After the question on the terminal.
    Asking,
    /// `--yes` answered the question already.
    Confirmed,
}

/// The error object of `diagnostics --json`, a wrong argument, as the
/// report is text only. Checked before `--json` without `--yes` is
/// refused as a change that cannot ask, which it is not.
pub fn json_refused(command: &Command) -> Option<String> {
    let Command::Diagnostics(args) = command else {
        return None;
    };

    args.confirm.json.then(|| {
        let said = Said::new(
            "diagnostics prints its report as text, leave out --json",
            None,
        );

        error_object(&said, Exit::Usage)
    })
}

/// Collects `selection`, prints it, and uploads it as `share` says.
#[expect(
    clippy::too_many_arguments,
    reason = "the ports and the terminal, each a seam the tests use"
)]
pub fn collect(
    selection: Selection,
    share: Share,
    runtime: &Handle,
    source: Arc<dyn DiagnosticSource>,
    transport: Arc<dyn Transport>,
    prompt: &mut dyn Prompt,
    out: &mut Out<'_>,
) -> Exit {
    // toolbox-lint: allow(unbounded-channel) The service sends on a runtime thread it must not block, a few notes for each collector.
    let (sender, notes) = channel();
    let handle = service::spawn(runtime, source, transport, Arc::new(Notes(sender)));

    let mut page = Page::default();

    handle.send(Request::Collect(selection));

    // A report is followed by its redacted form, the rest ends with
    // `Finished`.
    while let Ok(note) = notes.recv() {
        let finished = match &note {
            DiagnosticsNote::Finished(_, outcome) => !matches!(outcome, Outcome::Report(_)),
            DiagnosticsNote::Shareable(_) | DiagnosticsNote::Stopped(_) => true,
            DiagnosticsNote::Started(_)
            | DiagnosticsNote::Collecting(_)
            | DiagnosticsNote::Cancelled
            | DiagnosticsNote::Upload(_) => false,
        };

        page.apply(note);
        if finished {
            break;
        }
    }

    if let Some(exit) = say_missing(selection, &page.state, out) {
        return exit;
    }

    write!(out, "{}", page.report);
    if !page.report.ends_with('\n') {
        writeln!(out);
    }

    if share == Share::Skip {
        return Exit::Success;
    }

    let paint = out.paint();
    writeln!(out, "\n{}\n", paint.title("Upload", None));
    let note = "The report goes to bin.garudalinux.org as an encrypted paste. Whoever has the link can read it.";
    writeln!(out, "{}", paint.item(note));

    let Some(shareable) = page.shareable.take() else {
        return Exit::Failure;
    };

    let replaced = format!(
        "Values that name you or this machine, replaced before it goes: {}",
        shareable.total()
    );

    writeln!(out, "{}", paint.item(&replaced));

    if shareable.user_unread() {
        let kept = "Your user name could not be looked up, so it was not replaced";
        writeln!(out, "{}", paint.item(kept));
    }

    let asking = Asking::of_yes(share == Share::Confirmed);
    crate::apply::set_apart(prompt, asking, out);

    if let Some(refused) = interrupt::asked(prompt, asking, Ask::CONTINUE, runtime, out) {
        return refused;
    }

    handle.send(Request::Upload(shareable.into_text()));
    uploaded(&mut page, &notes, out)
}

/// Why there is no report, `None` when there is one.
fn say_missing(selection: Selection, state: &State, out: &mut Out<'_>) -> Option<Exit> {
    let id = selection.as_str();

    match state {
        State::Report => None,
        State::Unavailable if selection == Selection::One(Collector::PacmanLog) => {
            Some(unavailable("/var/log/pacman.log is missing", out))
        }
        State::Unavailable => {
            let what = format!("the program `{id}` needs is not installed");
            Some(unavailable(&what, out))
        }
        State::Refused(refusal) => {
            let why = match refusal {
                Refusal::Dismissed => "the password dialog was dismissed",
                Refusal::Denied => "root rights were not given",
                Refusal::NoAgent => "no password dialog could appear",
                Refusal::HelperMissing => "the helper is not installed",
            };

            say_error(out, &format!("no `{id}` report: {why}"));
            Some(Exit::Refused)
        }
        State::Failed(
            Failure::Stderr(words)
            | Failure::Helper(HelperFault::Ended { code: _, words } | HelperFault::Pkexec { words }),
        ) => {
            failure(
                out,
                &format!("no `{id}` report: the program failed"),
                Some(words),
            );
            Some(Exit::Failure)
        }
        State::Failed(reason) => {
            say_error(out, &format!("no `{id}` report: {reason}"));
            Some(Exit::Failure)
        }
        State::Idle | State::Running | State::Stopped => {
            let text = "the diagnostics collection stopped before it answered";
            say_error(out, text);
            Some(Exit::Failure)
        }
    }
}

fn uploaded(page: &mut Page, notes: &Receiver<DiagnosticsNote>, out: &mut Out<'_>) -> Exit {
    loop {
        match notes.recv_timeout(interrupt::LOOK_AGAIN) {
            Ok(note) => {
                let done = matches!(note, DiagnosticsNote::Upload(ShareNote::Uploaded(_)));
                page.apply(note);
                if done {
                    break;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some(signal) = interrupt::heard() {
                    let text = "stopped, but the report may have reached the server already";
                    warn(out.settings(), text);
                    return signal.exit();
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    let stopped = UploadProblem::Stopped;
    let problem = match &page.share {
        Upload::Done(paste) => {
            let facts = [
                ("link", paste.link.as_str()),
                ("delete", paste.delete_link.as_str()),
            ];

            write!(out, "\n{}", out.paint().facts("Uploaded", &facts));
            return Exit::Success;
        }
        Upload::Failed(problem) => problem,
        // The service went away before it told how the upload ended.
        Upload::Idle | Upload::Running => &stopped,
    };

    let what = format!("the upload failed ({})", problem.kind().as_str());
    failure(out, &what, problem.detail());
    Exit::Failure
}

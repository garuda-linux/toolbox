//! `garuda-toolbox diagnostics`: the page's collectors and upload, the
//! report on standard output.

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::args::Command;
use toolbox_cli::confirm::{Asking, Prompt};
use toolbox_privatebin::Transport;
use toolbox_services::diagnostics::page::{Page, State};
use toolbox_services::diagnostics::service::{self, DiagnosticsNote, DiagnosticsSink, Request};
use toolbox_services::share::{Upload, UploadProblem};
use toolbox_state::diagnostics::{Outcome, Selection};
use toolbox_system::DiagnosticSource;

use crate::interrupt::Ask;
use crate::out::{Out, Said, error_object};

struct Notes(parking_lot::Mutex<Sender<DiagnosticsNote>>);

impl DiagnosticsSink for Notes {
    fn note(&self, note: DiagnosticsNote) {
        // The command stopped listening: nothing is left to tell.
        self.0.lock().send(note).ok();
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
    let (sender, notes) = channel();
    let handle = service::spawn(
        runtime,
        source,
        transport,
        Arc::new(Notes(parking_lot::Mutex::new(sender))),
    );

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
            | DiagnosticsNote::UploadStarted
            | DiagnosticsNote::Uploaded(_) => false,
        };

        page.apply(note);
        if finished {
            break;
        }
    }

    let exit = match &page.state {
        State::Report => Exit::Success,
        State::Unavailable => Exit::Unavailable,
        State::Refused(_) => Exit::Refused,
        State::Idle | State::Running | State::Failed(_) | State::Stopped => Exit::Failure,
    };

    if page.state == State::Stopped {
        write!(out, "the diagnostics collection stopped before it answered");
    }

    write!(out, "{}", page.report);
    if !page.report.ends_with('\n') {
        writeln!(out);
    }

    if exit != Exit::Success || share == Share::Skip {
        return exit;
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
    let asking = Asking::of_yes(share == Share::Confirmed);
    crate::apply::set_apart(prompt, asking, out);

    if let Some(refused) = crate::interrupt::asked(prompt, asking, Ask::CONTINUE, runtime, out) {
        return refused;
    }

    handle.send(Request::Upload(shareable.into_text()));
    uploaded(&mut page, &notes, out)
}

fn uploaded(page: &mut Page, notes: &Receiver<DiagnosticsNote>, out: &mut Out<'_>) -> Exit {
    while let Ok(note) = notes.recv() {
        let done = matches!(note, DiagnosticsNote::Uploaded(_));
        page.apply(note);
        if done {
            break;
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
    crate::out::failure(out, &what, problem.detail().unwrap_or(""));
    Exit::Failure
}

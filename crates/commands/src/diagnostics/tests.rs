use core::sync::atomic::AtomicBool;
use std::collections::VecDeque;
use std::sync::Arc;

use toolbox_cli::Exit;
use toolbox_cli::confirm::Prompt;
use toolbox_services::diagnostics::DryRunTransport;
use toolbox_services::diagnostics::page::Page;
use toolbox_services::diagnostics::service::DiagnosticsNote;
use toolbox_state::diagnostics::{Collector, Outcome, Selection};
use toolbox_system::DiagnosticSource;

use super::{Share, collect};
use crate::out::{Out, OutputSettings};

struct Fixed(Outcome);

impl DiagnosticSource for Fixed {
    fn collect(&self, _collector: Collector, _cancel: &Arc<AtomicBool>) -> Option<Outcome> {
        Some(self.0.clone())
    }
}

struct Answers(VecDeque<&'static str>);

impl Prompt for Answers {
    fn is_terminal(&self) -> bool {
        true
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        self.0.pop_front().map(str::to_owned)
    }
}

/// Answers yes, but a SIGTERM came while the question waited.
struct TerminatedAtTheQuestion(Arc<crate::interrupt::Presses>);

impl Prompt for TerminatedAtTheQuestion {
    fn is_terminal(&self) -> bool {
        true
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        self.0.signal(crate::interrupt::Signal::Terminate);
        Some("y\n".to_owned())
    }
}

fn run(outcome: Outcome, share: Share, answers: &[&'static str]) -> (Exit, String) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut out = Vec::new();
    let exit = collect(
        Selection::One(Collector::Inxi),
        share,
        runtime.handle(),
        Arc::new(Fixed(outcome)),
        Arc::new(DryRunTransport),
        &mut Answers(answers.iter().copied().collect()),
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    (exit, String::from_utf8(out).unwrap())
}

#[test]
fn the_report_is_printed_as_the_page_shows_it() {
    let (exit, out) = run(Outcome::Report("CPU: fast".to_owned()), Share::Skip, &[]);

    assert_eq!(exit, Exit::Success);
    assert!(out.contains("CPU: fast"), "{out}");
}

#[test]
fn a_missing_program_is_unavailable() {
    let (exit, _) = run(Outcome::Unavailable, Share::Skip, &[]);

    assert_eq!(exit, Exit::Unavailable);
}

#[test]
fn an_upload_asks_first_and_prints_both_links() {
    let (exit, out) = run(
        Outcome::Report("CPU: fast".to_owned()),
        Share::Asking,
        &["y"],
    );

    assert_eq!(exit, Exit::Success);
    assert!(
        out.contains("\nUpload\n\n  The report goes to bin.garudalinux.org"),
        "{out}"
    );
    assert!(out.contains("\n\nUploaded\n\n  link    "), "{out}");
    assert!(out.contains("\n  delete  "), "{out}");
}

#[test]
fn a_declined_upload_keeps_the_report_local() {
    let (exit, out) = run(
        Outcome::Report("CPU: fast".to_owned()),
        Share::Asking,
        &["n"],
    );

    assert_eq!(exit, Exit::Declined);
    assert!(!out.contains("Uploaded"), "{out}");
}

#[test]
fn an_upload_that_never_ends_is_a_failure_without_links() {
    let (notes, heard) = std::sync::mpsc::channel();
    notes.send(DiagnosticsNote::UploadStarted).unwrap();
    drop(notes);

    let mut out = Vec::new();
    let exit = super::uploaded(
        &mut Page::default(),
        &heard,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    let out = String::from_utf8(out).unwrap();

    assert_eq!(exit, Exit::Failure);
    assert!(!out.contains("Uploaded"), "{out}");
}

#[test]
fn the_upload_names_the_count_of_replaced_values_before_it_asks() {
    let report = "CPU: fast\nmirror 8.8.4.4 and 8.8.4.4 again\n".to_owned();
    let (exit, out) = run(Outcome::Report(report), Share::Asking, &["n"]);

    assert_eq!(exit, Exit::Declined);
    assert!(out.contains("replaced before it goes: 2"), "{out}");
}

#[test]
fn a_blank_line_sets_the_upload_question_apart() {
    let (_, out) = run(
        Outcome::Report("CPU: fast".to_owned()),
        Share::Asking,
        &["n"],
    );

    assert!(out.ends_with("replaced before it goes: 0\n\n"), "{out:?}");
}

#[test]
fn a_confirmed_upload_asks_nothing() {
    let (exit, out) = run(
        Outcome::Report("CPU: fast".to_owned()),
        Share::Confirmed,
        &[],
    );

    assert_eq!(exit, Exit::Success);
    assert!(out.contains("\n\nUploaded\n\n  link    "), "{out}");
}

#[test]
fn a_signal_at_the_upload_question_ends_with_its_code_and_uploads_nothing() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let presses = crate::interrupt::listen(runtime.handle());
    let mut out = Vec::new();

    let exit = collect(
        Selection::One(Collector::Inxi),
        Share::Asking,
        runtime.handle(),
        Arc::new(Fixed(Outcome::Report("CPU: fast".to_owned()))),
        Arc::new(DryRunTransport),
        &mut TerminatedAtTheQuestion(presses),
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    let out = String::from_utf8(out).unwrap();
    assert_eq!(exit, Exit::Terminated, "{out}");
    assert!(!out.contains("Uploaded"), "{out}");
}

fn parsed(args: &[&str]) -> toolbox_cli::args::Command {
    <toolbox_cli::args::Cli as clap::Parser>::try_parse_from(
        core::iter::once("garuda-toolbox").chain(args.iter().copied()),
    )
    .unwrap()
    .command
    .unwrap()
}

/// With or without `--upload` and `--yes`, `--json` is a wrong argument
/// here, not a change that cannot ask.
#[test]
fn json_is_refused_as_usage_with_or_without_an_upload() {
    for args in [
        &["diagnostics", "inxi", "--json"][..],
        &["diagnostics", "inxi", "--upload", "--yes", "--json"],
    ] {
        let shown = super::json_refused(&parsed(args)).unwrap();
        let object: serde_json::Value = serde_json::from_str(&shown).unwrap();

        assert_eq!(
            object["error"]["message"], "diagnostics prints its report as text, leave out --json",
            "{args:?}"
        );
        assert_eq!(object["error"]["code"], 2_u64, "{args:?}");
    }

    assert_eq!(super::json_refused(&parsed(&["diagnostics", "inxi"])), None);
    assert_eq!(super::json_refused(&parsed(&["status", "--json"])), None);
}

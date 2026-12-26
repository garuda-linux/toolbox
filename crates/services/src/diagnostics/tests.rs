use core::sync::atomic::AtomicBool;
use std::sync::Arc;

use tokio::runtime::Runtime;
use toolbox_state::diagnostics::{Collector, Known, Outcome, Selection, redact};
use toolbox_system::DiagnosticSource;

use super::page::State;
use super::{Diagnostics, DryRunTransport, spawn};
use crate::share::Upload;
use crate::testing::{FixedClock, until};

/// 2026-10-18 12:41:05 UTC.
const COLLECTED: i64 = 1_792_327_265_i64;

/// Answers dmesg with a red line and every other collector as unavailable.
struct Fake;

impl DiagnosticSource for Fake {
    fn collect(&self, collector: Collector, _cancel: &Arc<AtomicBool>) -> Option<Outcome> {
        Some(match collector {
            Collector::Dmesg => Outcome::Report("\u{1b}[31mred\u{1b}[0m\nplain\n".to_owned()),
            Collector::Inxi
            | Collector::Health
            | Collector::SystemdAnalyze
            | Collector::Journal
            | Collector::PacmanLog => Outcome::Unavailable,
        })
    }
}

fn diagnostics(runtime: &Runtime) -> Diagnostics {
    let link = spawn(
        runtime.handle(),
        crate::waking::Wake::none(),
        Arc::new(Fake),
        Arc::new(DryRunTransport),
        Arc::new(FixedClock(jiff::Timestamp::from_second(COLLECTED).unwrap())),
    );

    Diagnostics::new(Some(link))
}

fn settle(diagnostics: &mut Diagnostics, done: impl Fn(&Diagnostics) -> bool) {
    until("the service never answered", || {
        diagnostics.take();

        done(diagnostics)
    });
}

#[test]
fn a_collected_report_is_plain_text_and_coloured_lines() {
    let runtime = Runtime::new().unwrap();
    let mut diagnostics = diagnostics(&runtime);

    diagnostics.collect(Selection::One(Collector::Dmesg));
    settle(&mut diagnostics, |shown| {
        shown.page().state == State::Report
    });

    assert_eq!(diagnostics.page().report, "red\nplain\n");
    assert_eq!(diagnostics.lines().len(), 2);
    assert_eq!(diagnostics.lines()[0][0].text, "red");
}

#[test]
fn every_report_moves_the_revision_even_with_lines_of_the_same_length() {
    let runtime = Runtime::new().unwrap();
    let mut diagnostics = diagnostics(&runtime);

    diagnostics.collect(Selection::One(Collector::Dmesg));
    settle(&mut diagnostics, |shown| {
        shown.page().state == State::Report
    });
    let first = diagnostics.revision();
    let length = diagnostics.lines().len();

    diagnostics.collect(Selection::One(Collector::Dmesg));
    settle(&mut diagnostics, |shown| {
        shown.page().state == State::Report && shown.revision() != first
    });
    assert_eq!(diagnostics.lines().len(), length);
}

#[test]
fn a_collected_report_is_stamped_with_the_clock_and_a_missing_one_is_not() {
    let runtime = Runtime::new().unwrap();
    let mut diagnostics = diagnostics(&runtime);

    diagnostics.collect(Selection::One(Collector::Dmesg));
    settle(&mut diagnostics, |shown| {
        shown.page().state == State::Report
    });
    assert_eq!(
        diagnostics.page().collected,
        jiff::Timestamp::from_second(COLLECTED).ok()
    );

    diagnostics.collect(Selection::One(Collector::Journal));
    settle(&mut diagnostics, |shown| {
        shown.page().state == State::Unavailable
    });
    assert_eq!(diagnostics.page().collected, None);
}

#[test]
fn the_dry_run_uploads_nowhere_and_still_gives_a_link() {
    let runtime = Runtime::new().unwrap();
    let mut diagnostics = diagnostics(&runtime);

    diagnostics.upload(Arc::new(redact("", &Known::default())));
    assert_eq!(
        diagnostics.page().share,
        Upload::Idle,
        "an empty text is no upload"
    );

    diagnostics.collect(Selection::One(Collector::Dmesg));
    settle(&mut diagnostics, |shown| shown.page().shareable.is_some());

    let shareable = diagnostics.page().shareable.clone().unwrap();
    diagnostics.upload(shareable);
    assert_eq!(diagnostics.page().share, Upload::Running);
    settle(&mut diagnostics, |shown| {
        shown.page().share.paste().is_some()
    });

    let shared = diagnostics.page().share.paste();
    assert!(shared.is_some_and(|paste| {
        paste
            .link
            .as_str()
            .starts_with("https://bin.garudalinux.org/?dryrun0000000000#")
    }));

    diagnostics.clear_upload();
    assert_eq!(diagnostics.page().share, Upload::Idle);
}

#[test]
fn a_missing_program_says_so() {
    let runtime = Runtime::new().unwrap();
    let mut diagnostics = diagnostics(&runtime);

    diagnostics.collect(Selection::One(Collector::Journal));
    settle(&mut diagnostics, |shown| {
        shown.page().state == State::Unavailable
    });

    assert_eq!(diagnostics.lines(), Vec::<Vec<toolbox_pty::Run>>::new());
}

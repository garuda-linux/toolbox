use toolbox_plan::WebUrl;
use toolbox_privatebin::Paste;
use toolbox_state::diagnostics::{Collector, Failure, Outcome, Refusal, Selection};

use super::super::service::DiagnosticsNote;
use super::{Changed, Page, State, step_of};
use crate::share::{ShareNote, Upload, UploadProblem};

const DMESG: Selection = Selection::One(Collector::Dmesg);

fn finished(outcome: Outcome) -> DiagnosticsNote {
    DiagnosticsNote::Finished(DMESG, outcome)
}

fn offline() -> UploadProblem {
    UploadProblem::Network("no network".to_owned())
}

fn with_report() -> Page {
    let mut page = Page::default();

    page.apply(DiagnosticsNote::Started(DMESG));
    page.apply(finished(Outcome::Report("kernel log\n".to_owned())));
    page
}

#[test]
fn a_fresh_page_is_idle_without_text_or_upload() {
    let page = Page::default();

    assert_eq!(page.state, State::Idle);
    assert_eq!(page.share, Upload::Idle);
    assert_eq!((page.selection, page.report.as_str()), (None, ""));
}

#[test]
fn a_report_keeps_when_it_came_in_until_the_next_start() {
    let mut page = with_report();
    assert_eq!(page.collected, None, "a page reads no clock itself");

    page.collected = Some(jiff::Timestamp::from_second(1_792_327_265).unwrap());

    page.apply(DiagnosticsNote::Started(Selection::All));
    assert_eq!(page.collected, None);
}

#[test]
fn a_start_shows_the_run_and_takes_the_old_report_away() {
    let mut page = with_report();

    assert_eq!(
        page.apply(DiagnosticsNote::Started(Selection::All)),
        Changed::Report { ready: false }
    );
    assert_eq!(page.state, State::Running);
    assert_eq!(page.selection, Some(Selection::All));
    assert_eq!(page.report, "");
}

#[test]
fn a_report_is_ready_for_the_clipboard() {
    let mut page = Page::default();

    page.apply(DiagnosticsNote::Started(DMESG));

    assert_eq!(
        page.apply(finished(Outcome::Report("kernel log\n".to_owned()))),
        Changed::Report { ready: true }
    );
    assert_eq!(page.state, State::Report);
    assert_eq!(page.selection, Some(DMESG));
    assert_eq!(page.report, "kernel log\n");
}

#[test]
fn an_empty_report_is_still_a_report() {
    let mut page = Page::default();

    page.apply(finished(Outcome::Report(String::new())));

    assert_eq!(page.state, State::Report);
}

#[test]
fn the_other_outcomes_are_states_without_text() {
    let denied = Failure::Stderr("dmesg: Operation not permitted".to_owned());
    for (outcome, state) in [
        (Outcome::Unavailable, State::Unavailable),
        (
            Outcome::Refused(Refusal::Dismissed),
            State::Refused(Refusal::Dismissed),
        ),
        (
            Outcome::Refused(Refusal::Denied),
            State::Refused(Refusal::Denied),
        ),
        (
            Outcome::Refused(Refusal::NoAgent),
            State::Refused(Refusal::NoAgent),
        ),
        (
            Outcome::Refused(Refusal::HelperMissing),
            State::Refused(Refusal::HelperMissing),
        ),
        (Outcome::Failed(denied.clone()), State::Failed(denied)),
    ] {
        let mut page = with_report();

        assert_eq!(
            page.apply(finished(outcome)),
            Changed::Report { ready: false }
        );
        assert_eq!(page.report, "", "{state:?} kept the old report");
        assert_eq!(page.state, state);
    }
}

/// The window words a stopped collection by its id, so it has no text of
/// its own.
#[test]
fn a_stopped_collection_is_a_state_without_text() {
    let mut page = with_report();

    assert_eq!(
        page.apply(DiagnosticsNote::Stopped(Selection::All)),
        Changed::Report { ready: false }
    );
    assert_eq!(page.state, State::Stopped);
    assert_eq!(page.report, "");
}

#[test]
fn a_full_report_counts_its_collectors_from_one() {
    let mut page = Page::default();

    page.apply(DiagnosticsNote::Started(Selection::All));

    assert_eq!(
        page.apply(DiagnosticsNote::Collecting(Collector::Inxi)),
        Changed::Status
    );
    assert_eq!(page.part, Some(Collector::Inxi));
    assert_eq!(step_of(Collector::Inxi), 1_i32);

    page.apply(DiagnosticsNote::Collecting(Collector::Health));
    assert_eq!(page.part, Some(Collector::Health));
    assert_eq!(step_of(Collector::Health), 2_i32);

    page.apply(DiagnosticsNote::Finished(
        Selection::All,
        Outcome::Report("full\n".to_owned()),
    ));
    assert_eq!(page.part, None);
}

#[test]
fn a_cancel_returns_to_idle() {
    let mut page = Page::default();

    page.apply(DiagnosticsNote::Started(Selection::All));
    page.apply(DiagnosticsNote::Collecting(Collector::Journal));

    assert_eq!(page.apply(DiagnosticsNote::Cancelled), Changed::Status);
    assert_eq!(page.state, State::Idle);
    assert_eq!(page.part, None);
}

#[test]
fn an_upload_keeps_the_report_and_ends_with_a_link_or_a_reason() {
    let mut page = with_report();

    assert_eq!(
        page.apply(DiagnosticsNote::Upload(ShareNote::Started)),
        Changed::Upload { done: false }
    );
    assert_eq!(page.share, Upload::Running);

    let paste = Paste {
        link: WebUrl::from_static("https://bin.garudalinux.org/?abc#key"),
        delete_link: WebUrl::from_static(
            "https://bin.garudalinux.org/?pasteid=abc&deletetoken=token",
        ),
    };

    assert_eq!(
        page.apply(DiagnosticsNote::Upload(ShareNote::Uploaded(Ok(
            paste.clone()
        )))),
        Changed::Upload { done: true }
    );
    assert_eq!(page.share, Upload::Done(paste.clone()));
    assert_eq!(page.share.paste(), Some(&paste));
    assert_eq!(page.report, "kernel log\n");

    page.apply(DiagnosticsNote::Upload(ShareNote::Started));
    assert_eq!(page.share.paste(), None, "a new upload kept the old link");

    assert_eq!(
        page.apply(DiagnosticsNote::Upload(ShareNote::Uploaded(Err(offline())))),
        Changed::Upload { done: false }
    );
    assert_eq!(page.share, Upload::Failed(offline()));

    page.share.clear();
    assert_eq!(page.share, Upload::Idle);
}

#[test]
fn a_new_collection_takes_the_last_upload_away() {
    let mut page = with_report();

    let paste = Paste {
        link: WebUrl::from_static("https://bin.garudalinux.org/?abc#key"),
        delete_link: WebUrl::from_static("https://bin.example/?pasteid=a"),
    };

    page.apply(DiagnosticsNote::Upload(ShareNote::Uploaded(Ok(paste))));
    page.apply(DiagnosticsNote::Started(Selection::All));

    assert_eq!(
        page.share,
        Upload::Idle,
        "the old link stayed above the new report"
    );
}

#[test]
fn a_coloured_report_keeps_its_colours_to_show_and_a_plain_form_for_copy_and_upload() {
    let mut page = Page::default();
    let printed = "\u{1b}[31m<b>fai\u{200b}led</b>\u{1b}[0m & \u{202e}done\n";

    page.apply(finished(Outcome::Report(printed.to_owned())));

    assert_eq!(page.report, "<b>failed</b> & done\n");
    assert_eq!(page.raw, printed);
}

#[test]
fn a_start_and_the_other_outcomes_take_the_report_away() {
    for note in [
        DiagnosticsNote::Started(DMESG),
        DiagnosticsNote::Cancelled,
        finished(Outcome::Unavailable),
    ] {
        let mut page = Page::default();

        page.apply(finished(Outcome::Report(
            "\u{1b}[32mok\u{1b}[0m\n".to_owned(),
        )));
        page.apply(note);

        assert_eq!((page.report.as_str(), page.raw.as_str()), ("", ""));
    }
}

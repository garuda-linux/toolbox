use core::time::Duration;

use tokio::sync::mpsc::unbounded_channel;
use toolbox_plan::StepId;
use toolbox_plan::protocol::Event;

use crate::apply::{ApplyHandle, Report, Reporter};
use crate::waking::Wake;

const KIB: usize = 1024;

fn printed(bytes: usize) -> Event {
    Event::Output {
        step: StepId::new(1),
        data: "x".repeat(bytes),
    }
}

fn output(bytes: usize) -> Report {
    Report::Step(printed(bytes))
}

#[test]
fn a_mebibyte_of_output_comes_in_parts_of_the_budget() {
    let (reports, handle) = ApplyHandle::feeding(Wake::none());
    for _ in 0..256_u32 {
        reports.send(output(4 * KIB));
    }

    let (first, more) = handle.reports_within(128 * KIB);

    assert_eq!(first.len(), 32);
    assert!(more, "the rest waits for the next frame");
}

#[test]
fn reports_without_output_cost_nothing() {
    let (reports, handle) = ApplyHandle::feeding(Wake::none());
    for _ in 0..1000_u32 {
        reports.send(Report::CancelWaits);
    }

    let (taken, more) = handle.reports_within(128 * KIB);

    assert_eq!(taken.len(), 1000);
    assert!(!more);
}

#[test]
fn one_report_larger_than_the_budget_still_goes() {
    let (reports, handle) = ApplyHandle::feeding(Wake::none());
    reports.send(output(512 * KIB));
    let finished = Report::PlanFinished { succeeded: true };

    reports.send(finished.clone());

    let (first, more) = handle.reports_within(128 * KIB);
    assert_eq!(first, [output(512 * KIB)]);
    assert!(more, "the next report waits for the next frame");

    let (rest, after) = handle.reports_within(128 * KIB);
    assert_eq!(rest, [finished]);
    assert!(!after, "nothing waits after the last report");
}

/// A window that keeps up empties the queue at every look.
#[tokio::test]
async fn output_taken_with_the_last_report_counts_as_read() {
    let (sender, reports) = crate::waking::channel(Wake::none());
    let reporter = Reporter::new(sender);
    let (commands, _) = unbounded_channel();
    let handle = ApplyHandle {
        commands,
        reports,
        gate: reporter.gate.clone(),
    };

    for _ in 0..32_u32 {
        tokio::time::timeout(Duration::from_secs(5), reporter.step(printed(64 * KIB)))
            .await
            .expect("the gate waits for output the window has read");

        let (_, more) = handle.reports_within(128 * KIB);

        assert!(!more);
    }
}

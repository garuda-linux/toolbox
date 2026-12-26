//! systemd counts most services as started before they did anything, so
//! one that ends with an error shows only a moment later.

use core::time::Duration;
use std::thread;

use toolbox_plan::StepId;
use toolbox_plan::procedure::Command;
use toolbox_plan::protocol::Outcome;

use super::targets::unanswered;
use super::{EventSink, Runner};
use crate::QueryKind;
use crate::report::failure;

/// Together about a second.
const LOOKS: usize = 10;
const PAUSE: Duration = Duration::from_millis(100);

/// The property systemd answers first for each unit.
const UNIT: &str = "Id=";

/// The types whose start ends before the service says that it is ready.
const UNREADY_TYPES: [&str; 3] = ["simple", "exec", "idle"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Start {
    /// May still fail, also one that waits for its next automatic start.
    Unsure,
    Settled,
    Failed,
}

/// Runs `show` until no unit may still fail or the time is over.
pub(super) fn watch(
    step: StepId,
    show: &Command,
    runner: &mut dyn Runner,
    sink: &mut dyn EventSink,
) -> Outcome {
    let mut looks = 1..LOOKS;

    loop {
        let lines = match runner.query(show, QueryKind::Listing) {
            Ok(lines) => lines,
            Err(error) => return unanswered(step, show, &error, sink),
        };

        if starts(&lines).any(|(_, start)| start == Start::Unsure) && looks.next().is_some() {
            thread::sleep(PAUSE);
            continue;
        }

        let failed: Vec<&str> = starts(&lines)
            .filter(|(_, start)| *start == Start::Failed)
            .map(|(unit, _)| unit)
            .collect();

        if failed.is_empty() {
            return Outcome::Succeeded;
        }

        let journal = if show.arguments().iter().any(|argument| argument == "--user") {
            "journalctl -b --user"
        } else {
            "journalctl -b"
        };

        return failure(
            step,
            sink,
            format!(
                "failed right after the start: {}\r\nThe log says why: {journal} -u {}",
                failed.join(" "),
                failed.join(" -u ")
            ),
        );
    }
}

fn starts(lines: &[String]) -> impl Iterator<Item = (&str, Start)> {
    lines
        .chunk_by(|_, next| !next.starts_with(UNIT))
        .filter_map(|unit| {
            let name = unit.first()?.strip_prefix(UNIT)?;
            let is = |property: &str, value: &str| {
                unit.iter()
                    .any(|line| line.split_once('=') == Some((property, value)))
            };

            // Only a service has a type.
            let unready = UNREADY_TYPES.iter().any(|kind| is("Type", kind));

            Some((
                name,
                if is("ActiveState", "failed") {
                    Start::Failed
                } else if unready && !is("ActiveState", "inactive") {
                    Start::Unsure
                } else {
                    Start::Settled
                },
            ))
        })
}

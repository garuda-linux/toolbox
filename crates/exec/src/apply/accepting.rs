//! [`Invocation::RunAccepting`](toolbox_plan::procedure::Invocation):
//! an exit code that ends the part well, unless the output shows the
//! program crashed with it.

use toolbox_plan::StepId;
use toolbox_plan::procedure::{Accepted, Command};
use toolbox_plan::protocol::{Event, Failure, Outcome};

use super::{EventSink, Runner};
use crate::report::note;

/// Passes every event on and looks for `marker` in the output.
struct Watch<'a> {
    sink: &'a mut dyn EventSink,
    marker: Option<&'static str>,
    seen: bool,
    /// The end of the output so far, since the terminal may cut the
    /// marker across two chunks.
    tail: String,
}

impl EventSink for Watch<'_> {
    fn send(&mut self, event: Event) {
        if let (Event::Output { step: _, data }, Some(marker)) = (&event, self.marker)
            && !self.seen
        {
            self.tail.push_str(data);
            self.seen = self.tail.contains(marker);

            let keep = self.tail.len().saturating_sub(marker.len());
            let cut = (keep..=self.tail.len())
                .find(|&at| self.tail.is_char_boundary(at))
                .unwrap_or(self.tail.len());

            self.tail.drain(..cut);
        }

        self.sink.send(event);
    }
}

pub(super) fn run(
    step: StepId,
    command: &Command,
    accepted: Accepted,
    runner: &mut dyn Runner,
    sink: &mut dyn EventSink,
) -> Outcome {
    let mut watch = Watch {
        sink,
        marker: accepted.unless_printed,
        seen: false,
        tail: String::new(),
    };

    let outcome = runner.run(step, command, &mut watch);
    let crashed = watch.seen;

    match outcome {
        Outcome::Failed {
            cause: Failure::ExitCode { code },
            cleanup_failed: _,
        } if code == accepted.code && !crashed => {
            note(step, sink, accepted.means, Outcome::Succeeded)
        }
        Outcome::Succeeded
        | Outcome::Skipped
        | Outcome::Cancelled
        | Outcome::Failed {
            cause: _,
            cleanup_failed: _,
        } => outcome,
    }
}

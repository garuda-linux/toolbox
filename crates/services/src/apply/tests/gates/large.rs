//! A request that does not fit into the socket's buffer. Its end waits
//! until the helper reads, which is after the password.

use core::time::Duration;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use toolbox_plan::Plan;
use toolbox_plan::protocol::{Answer, Event, Mode, Outcome, encode};

use super::fakes::{Scripted, UserFake, lines, serve_when, wire};
use super::{finished_as, refresh};
use crate::apply::{ApplyCommand, Report};

struct Desk {
    folder: TempDir,
}

impl Desk {
    fn new() -> Self {
        Self {
            folder: TempDir::new().unwrap(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Reads its stdin once the password question is answered, for which
    /// `answered` appears, and gives up after two seconds. It notes the
    /// line behind the request.
    fn helper(&self) -> Scripted {
        let script = format!(
            "for _ in $(seq 40); do [ -e '{answered}' ] && break; sleep 0.05; done; \
             [ -e '{answered}' ] || exit 1; \
             IFS= read -r request; IFS= read -r next; printf '%s\\n' \"$next\" > '{behind}'; \
             printf '%s' '{events}'",
            answered = self.path("answered").display(),
            behind = self.path("behind").display(),
            events = [
                Event::Accepted,
                finished_as(1, Outcome::Cancelled),
                Event::Done
            ]
            .iter()
            .map(|event| encode(event).unwrap())
            .collect::<String>()
        );

        Scripted {
            script,
            mode: Mode::Run,
            user: UserFake {
                log: self.path("user"),
                hold: Duration::ZERO,
                outcome: Outcome::Succeeded,
            },
        }
    }
}

/// Above the 208 KiB a socket holds by default.
fn large() -> Plan {
    let plan = Plan::new(vec![refresh(); 9_000]);
    let request = crate::apply::root::request(&plan.clone().into_segments(), Mode::Run);
    assert!(encode(&request).unwrap().len() > 300_000);
    plan
}

fn starts(report: &Report) -> bool {
    matches!(report, Report::PlanStarted { plan: _, steps: _ })
}

fn answer(password: &Path) {
    fs::write(password, "").unwrap();
}

#[tokio::test]
async fn a_cancel_during_a_large_request_lies_right_behind_it() {
    let desk = Desk::new();
    let answered = desk.path("answered");
    let waits = |report: &Report| {
        if *report == Report::CancelWaits {
            answer(&answered);
        }

        starts(report)
    };

    let reports = serve_when(desk.helper(), large(), waits, vec![ApplyCommand::Cancel]).await;

    let told = reports
        .iter()
        .position(|report| *report == Report::CancelWaits);

    let spoke = reports
        .iter()
        .position(|report| matches!(report, Report::Step(_)));

    assert!(told.is_some() && told < spoke, "the Console said nothing");
    assert_eq!(lines(&desk.path("behind")), [wire(&Answer::Cancel)]);
}

/// The question goes, so the helper never reads.
#[tokio::test]
async fn a_finish_during_a_large_request_ends_the_question() {
    let desk = Desk::new();
    let mut helper = desk.helper();
    "exec sleep 60".clone_into(&mut helper.script);

    let run = serve_when(helper, large(), starts, vec![ApplyCommand::Finish]);
    let reports = tokio::time::timeout(Duration::from_secs(10), run)
        .await
        .unwrap();

    assert_eq!(
        reports.last(),
        Some(&Report::PlanFinished { succeeded: false })
    );
}

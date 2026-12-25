//! The stored text of every message of an apply session, so a change of
//! one is seen and moves [`PROTOCOL_VERSION`].

use std::fs;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{
    Answer, Event, Failure, Mode, Outcome, PROTOCOL_VERSION, Request, TerminalSize, encode, step,
};
use crate::procedure::tests::root_actions::every_root_action;
use crate::protocol::Leftover;
use crate::repair::RepairMount;
use crate::{RootAction, StepId};

const STEP: StepId = StepId::new(2);

fn requests() -> [Request; 2] {
    let steps = vec![
        step(1, RootAction::RefreshKeyring),
        step(2, RootAction::CleanPackageCache),
    ];

    let mut gated = Request::new(Mode::Run, steps.clone());
    gated.gates.push(STEP);

    [gated, Request::new(Mode::DryRun, steps)]
}

fn outcomes() -> [Outcome; 6] {
    let failed = |cause, cleanup_failed| Outcome::Failed {
        cause,
        cleanup_failed,
    };

    let mounted = Leftover::Mounted {
        place: RepairMount::Root,
    };

    [
        Outcome::Succeeded,
        failed(Failure::ExitCode { code: 1 }, vec![mounted, Leftover::Open]),
        failed(Failure::Signal { signal: 9 }, Vec::new()),
        failed(Failure::Unknown, Vec::new()),
        Outcome::Skipped,
        Outcome::Cancelled,
    ]
}

fn events() -> Vec<Event> {
    let mut events = vec![
        Event::Accepted,
        Event::OthersRun,
        Event::Rejected {
            reason: "no steps".to_owned(),
        },
        Event::Waiting { step: STEP },
        Event::Started { step: STEP },
        Event::Output {
            step: STEP,
            data: "done\r\n".to_owned(),
        },
        Event::Done,
    ];

    events.extend(outcomes().map(|outcome| Event::Finished {
        step: STEP,
        outcome,
    }));

    events
}

fn answers() -> [Answer; 5] {
    [
        Answer::Input {
            data: "y\r".to_owned(),
        },
        Answer::Resize {
            size: TerminalSize {
                columns: 80,
                rows: 24,
            },
        },
        Answer::Cancel,
        Answer::Finish,
        Answer::Proceed { step: STEP },
    ]
}

fn lines<T>(messages: &[T]) -> String
where
    T: Serialize,
{
    messages
        .iter()
        .map(|message| encode(message).unwrap())
        .collect()
}

/// The version, then one message per line.
fn messages() -> String {
    [
        format!("{PROTOCOL_VERSION}\n"),
        lines(&requests()),
        lines(&every_root_action()),
        lines(&events()),
        lines(&answers()),
    ]
    .concat()
}

/// The lines only one side has, `-` for a stored one and `+` for a new one.
fn changed_lines(stored: &str, current: &str) -> Vec<String> {
    let only_in = |sign: char, text: &str, other: &str| -> Vec<String> {
        text.lines()
            .filter(|line| !other.lines().any(|kept| kept == *line))
            .map(|line| format!("{sign}{line}"))
            .collect()
    };

    let mut changed = only_in('-', stored, current);
    changed.extend(only_in('+', current, stored));
    changed
}

/// To refresh the file after a wanted change, raise [`PROTOCOL_VERSION`] and
/// run this test with `UPDATE_SNAPSHOTS=1`.
#[test]
fn a_changed_message_needs_a_new_protocol_version() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/protocol/messages.txt");
    let stored = fs::read_to_string(&file).unwrap();
    let current = messages();

    if stored == current {
        return;
    }

    let changed = changed_lines(&stored, &current);

    assert_ne!(
        stored.lines().next(),
        current.lines().next(),
        "messages changed, but PROTOCOL_VERSION did not: {changed:#?}"
    );
    assert!(
        std::env::var_os("UPDATE_SNAPSHOTS").is_some_and(|update| update == "1"),
        "UPDATE_SNAPSHOTS=1 writes the messages of the new version: {changed:#?}"
    );
    fs::write(&file, current).unwrap();
}

#[test]
fn a_removed_message_is_named_as_changed() {
    assert_eq!(changed_lines("1\na\nb\n", "1\na\n"), ["-b"]);
    assert_eq!(changed_lines("1\na\n", "1\nb\n"), ["-a", "+b"]);
}

/// The names of the variants of `T`, which serde lists when it meets an
/// unknown one.
fn variants<T>(tag: &str) -> Vec<String>
where
    T: DeserializeOwned,
{
    let error = serde_json::from_str::<T>(&format!(r#"{{"{tag}":"?"}}"#))
        .err()
        .unwrap()
        .to_string();

    let (_, names) = error.split_once("expected").unwrap();
    names
        .split('`')
        .skip(1)
        .step_by(2)
        .map(|name| format!(r#""{tag}":"{name}""#))
        .collect()
}

#[test]
fn every_event_answer_and_outcome_has_a_sample() {
    let stored = messages();
    let kinds = [
        variants::<Event>("type"),
        variants::<Answer>("type"),
        variants::<Outcome>("result"),
        variants::<Failure>("kind"),
        variants::<Leftover>("left"),
    ];

    for names in kinds {
        assert!(names.len() > 1, "{names:?}");

        for name in names {
            assert!(stored.contains(&name), "{name}");
        }
    }
}

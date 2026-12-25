//! The words beside the Console's title: what runs, or how it ended.

use std::borrow::Cow;

use egui::Context;
use toolbox_core::features::console::ending::Ending;
use toolbox_core::features::console::run::RunName;
use toolbox_gui_kit::widgets::Tone;
use toolbox_plan::protocol::Mode;
use toolbox_plan::{UnitName, UnitOperation};

use crate::console::{Console, Status};
use crate::i18n::{self, Arg};

type Words = (Cow<'static, str>, Tone);

pub(super) fn state_words(ctx: &Context, console: &Console, mode: Mode) -> Words {
    if console.stopping() {
        return (i18n::text(ctx, "console-status-stopping"), Tone::Accent);
    }

    end_words(ctx, console, mode).unwrap_or_else(|| changes_words(ctx, console, mode))
}

/// The Console's words for a run that ended, where the toast and the
/// notification have none of their own: a page's run, a dry run, one the
/// user stopped and one with steps that had nothing to do.
pub fn end_words(ctx: &Context, console: &Console, mode: Mode) -> Option<Words> {
    let ending = (console.status() == Status::Succeeded).then(|| console.ending(mode));
    if ending == Some(Ending::Tested) {
        return Some(ending_words(ctx, Ending::Tested));
    }

    page_run_words(ctx, console).or_else(|| {
        if console.stopped() {
            return Some((i18n::text(ctx, "console-status-stopped"), Tone::Neutral));
        }

        let short = ending.filter(|&ending| ending != Ending::Applied)?;
        Some(ending_words(ctx, short))
    })
}

/// The words of a run a page started by its own name, `None` for a run
/// that applies changes and once the output was cleared.
fn page_run_words(ctx: &Context, console: &Console) -> Option<Words> {
    if console.status() == Status::Idle {
        return None;
    }

    let words = match console.run_name() {
        RunName::Queue | RunName::Changes => return None,
        RunName::Edit { file } => edit_words(ctx, console, file),
        RunName::Unit { operation, unit } => {
            let ids = operation_ids(*operation);
            unit_words(ctx, console, ids, unit)
        }
        RunName::Logs { unit } => {
            let ids = [
                "console-logs-running",
                "console-logs-done",
                "console-logs-failed",
            ];

            unit_words(ctx, console, ids, unit)
        }
        RunName::Test => test_words(ctx, console),
    };

    Some(words)
}

fn changes_words(ctx: &Context, console: &Console, mode: Mode) -> Words {
    match console.status() {
        Status::Idle => (i18n::text(ctx, "console-idle"), Tone::Neutral),
        Status::Running => {
            // An update may find nothing to do, so it applies no changes yet.
            let id = if console.run_name() == &RunName::Changes {
                "console-status-running-run"
            } else {
                "console-status-running"
            };

            (i18n::text(ctx, id), Tone::Accent)
        }
        Status::Succeeded => {
            let ending = console.ending(mode);
            if ending == Ending::Applied && console.run_name() == &RunName::Changes {
                (i18n::text(ctx, "console-status-finished"), Tone::Success)
            } else {
                ending_words(ctx, ending)
            }
        }
        Status::Failed => {
            let id = if console.any_succeeded() {
                "console-status-failed"
            } else {
                "console-status-none-applied"
            };

            (i18n::text(ctx, id), Tone::Error)
        }
    }
}

/// The editor changed a copy, so its end says nothing was applied yet.
fn edit_words(ctx: &Context, console: &Console, file: &str) -> Words {
    let (id, tone) = match console.status() {
        Status::Idle | Status::Running => ("console-edit-running", Tone::Accent),
        Status::Succeeded => ("console-edit-closed", Tone::Neutral),
        Status::Failed if console.cancelled() || console.never_started() => {
            ("console-edit-cancelled", Tone::Neutral)
        }
        Status::Failed => ("console-edit-failed", Tone::Error),
    };

    let file = Arg::from(file);
    (i18n::text_with(ctx, id, &[("file", file)]), tone)
}

/// The texts of a run, its good end and its failure.
const fn operation_ids(operation: UnitOperation) -> [&'static str; 3] {
    match operation {
        UnitOperation::Start => [
            "console-start-running",
            "console-start-done",
            "console-start-failed",
        ],
        UnitOperation::Stop => [
            "console-stop-running",
            "console-stop-done",
            "console-stop-failed",
        ],
        UnitOperation::Restart => [
            "console-restart-running",
            "console-restart-done",
            "console-restart-failed",
        ],
        UnitOperation::Reload => [
            "console-reload-running",
            "console-reload-done",
            "console-reload-failed",
        ],
    }
}

/// A test applied nothing, however it ended.
fn test_words(ctx: &Context, console: &Console) -> Words {
    let (id, tone) = match console.status() {
        Status::Idle | Status::Running => ("console-test-running", Tone::Accent),
        Status::Succeeded => ("console-test-done", Tone::Success),
        Status::Failed if console.stopped() => ("console-test-stopped", Tone::Neutral),
        Status::Failed => ("console-test-failed", Tone::Error),
    };

    (i18n::text(ctx, id), tone)
}

fn unit_words(
    ctx: &Context,
    console: &Console,
    [running, done, failed]: [&str; 3],
    unit: &UnitName,
) -> Words {
    let (id, tone) = match console.status() {
        Status::Idle | Status::Running => (running, Tone::Accent),
        Status::Succeeded => (done, Tone::Success),
        Status::Failed if console.cancelled() => ("console-unit-cancelled", Tone::Neutral),
        Status::Failed if console.never_started() => ("console-unit-never-ran", Tone::Neutral),
        Status::Failed => (failed, Tone::Error),
    };

    let unit = Arg::from(unit.as_str());
    (i18n::text_with(ctx, id, &[("unit", unit)]), tone)
}

fn ending_words(ctx: &Context, ending: Ending) -> Words {
    match ending {
        Ending::Applied => (i18n::text(ctx, "console-status-succeeded"), Tone::Success),
        Ending::Partly { skipped } => {
            let count = [("count", Arg::from(skipped))];
            let words = i18n::text_with(ctx, "console-status-partly", &count);
            (words, Tone::Success)
        }
        Ending::Nothing => (i18n::text(ctx, "console-status-nothing"), Tone::Success),
        Ending::Tested => (i18n::text(ctx, "console-status-tested"), Tone::Neutral),
    }
}

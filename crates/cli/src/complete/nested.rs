//! Names the program knows itself: its commands and its reports.

use core::iter;
use std::ffi::OsString;

use clap_complete::engine::{CompletionCandidate, complete};
use strum::VariantArray as _;
use toolbox_state::diagnostics::{Collector, Selection};

use super::{Quoting, Source};
use crate::queued;

/// The options of a change that belong to `queue apply`, and `--version`,
/// which clap adds to the top command.
const NEVER_QUEUED: [&str; 6] = ["--yes", "-y", "--dry-run", "--json", "--version", "-V"];

/// The commands below the ones typed after `help`. The last word is the
/// one being completed.
pub(super) fn help_commands(words: &[String]) -> Vec<String> {
    let Some((current, before)) = words.split_last() else {
        return Vec::new();
    };

    let Some(at) = before.iter().position(|word| word == "help") else {
        return Vec::new();
    };

    let mut top = crate::command();
    top.build();

    let mut command = &top;
    for word in before.iter().skip(at + 1) {
        let Some(sub) = command.find_subcommand(word) else {
            return Vec::new();
        };

        command = sub;
    }

    command
        .get_subcommands()
        .filter(|sub| !sub.is_hide_set())
        .map(|sub| sub.get_name().to_owned())
        .filter(|name| name.starts_with(current.as_str()))
        .collect()
}

/// The reports of `diagnostics`, `all` last.
pub(super) fn reports(current: &str) -> Vec<String> {
    Collector::VARIANTS
        .iter()
        .map(|collector| Selection::One(*collector))
        .chain([Selection::All])
        .map(Selection::as_str)
        .filter(|name| name.starts_with(current))
        .map(str::to_owned)
        .collect()
}

/// The words after `queue add` completed as the command they type. The
/// last word is the one being completed.
pub(super) fn queued(
    source: Source,
    quoting: Quoting,
    words: &[String],
) -> Vec<CompletionCandidate> {
    let Some(at) = words
        .windows(2)
        .position(|pair| matches!(pair, [queue, add] if queue == "queue" && add == "add"))
    else {
        return Vec::new();
    };

    let typed: Vec<&str> = words.iter().skip(at + 2).map(String::as_str).collect();
    let change: Vec<OsString> = iter::once(super::BIN)
        .chain(typed.iter().copied())
        .map(OsString::from)
        .collect();

    let before = typed
        .split_last()
        .map_or(&[][..], |(_current, before)| before);

    let mut command = super::command(source, quoting);
    let Some(refused) = refused_after(&command, before) else {
        return Vec::new();
    };

    let index = change.len() - 1;
    let mut offered = complete(&mut command, change, index, None).unwrap_or_default();

    offered.retain(|candidate| {
        !refused
            .iter()
            .map(String::as_str)
            .chain(NEVER_QUEUED)
            .any(|name| candidate.get_value() == name)
    });

    offered
}

/// The commands and the window's options that can follow `words` and that
/// the queue does not take, by every name the commands have. `None` when
/// it takes nothing after `words`. Options and their values name no
/// command.
fn refused_after(top: &clap::Command, words: &[&str]) -> Option<Vec<String>> {
    let mut path = Vec::new();
    let mut command = top;

    for word in words {
        if let Some(sub) = command.find_subcommand(word) {
            path.push(sub.get_name());
            command = sub;
        }
    }

    let window = top
        .get_arguments()
        .filter(|argument| !argument.is_global_set())
        .filter_map(|argument| argument.get_long())
        .map(|name| format!("--{name}"));

    queued::leads_to_one(&path).then(|| {
        command
            .get_subcommands()
            .filter(|sub| !queued::leads_to_one(&[path.as_slice(), &[sub.get_name()]].concat()))
            .flat_map(|sub| iter::once(sub.get_name()).chain(sub.get_all_aliases()))
            .chain(["help"])
            .map(str::to_owned)
            .chain(window)
            .collect()
    })
}

/// The reports as actions when `--page` names the Diagnostics page. The
/// last word is the one being completed.
pub(super) fn actions(words: &[String]) -> Vec<String> {
    let Some((current, before)) = words.split_last() else {
        return Vec::new();
    };

    let page = before.iter().enumerate().find_map(|(at, word)| {
        word.strip_prefix("--page=").or_else(|| {
            (word == "--page")
                .then(|| before.get(at + 1))
                .flatten()
                .map(String::as_str)
        })
    });

    if page == Some("diagnostics") {
        reports(current)
    } else {
        Vec::new()
    }
}

/// clap's engine reads a word that names a command as that command even
/// where it is an option's value, so `--page services --action <Tab>`
/// would offer the commands of `services`. The values before the `cursor`
/// are blanked for the engine. The completers read the words as typed.
pub(super) fn blank_window_values(words: &mut [OsString], cursor: usize) {
    let mut a_value = false;
    for word in words.iter_mut().take(cursor) {
        let valued = word == "--page" || word == "--action";
        if a_value {
            word.clear();
        }

        a_value = valued;
    }
}

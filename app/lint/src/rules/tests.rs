mod adapter_outside_ports;
mod artifacts;
mod blank_before;
mod blocking_in_async;
mod bounds_on_type;
mod catch_unwind;
mod comment_lines;
mod comment_style;
mod commented_code;
mod deref_inheritance;
mod dialog_answers;
mod discarded_result;
mod doc_restating;
mod domain_registered;
mod error_as_text;
mod exists_hides_failure;
mod filler;
mod getter_prefix;
mod glob_reexport;
mod guard_without_reason;
mod io_in_pure_crate;
mod lost_read_error;
mod no_shell_command;
mod program_path;
mod raw_focus;
mod restating;
mod scroll_bars;
mod semicolon;
mod separate;
mod string_error;
mod sudo_once;
mod suppression;
mod tests_in_file;
mod unbounded_channel;
mod variant_label;

use std::collections::BTreeSet;
use std::path::Path;

use super::{lint_file, lint_text};
use crate::source::Place;

fn rules(text: &str) -> Vec<&'static str> {
    lint_text(text)
        .into_iter()
        .map(|finding| finding.rule)
        .collect()
}

fn count(rule: &str, text: &str) -> usize {
    rules(text)
        .into_iter()
        .filter(|found| *found == rule)
        .count()
}

/// The lines `rule` reports in `text` as if it were a shipped file.
fn lines(rule: &str, text: &str) -> Vec<usize> {
    lint_file(Path::new("crates/x/src/lib.rs"), text)
        .into_iter()
        .filter(|finding| finding.rule == rule)
        .map(|finding| finding.at.row + 1)
        .collect()
}

/// Findings of `rule` in `text` as if it were the file at `path`.
fn count_at(rule: &str, path: &str, text: &str) -> usize {
    lint_file(Path::new(path), text)
        .into_iter()
        .filter(|finding| finding.rule == rule)
        .count()
}

#[test]
fn a_missing_tree_is_reported_as_unparsed() {
    let place = Place::new(Path::new("crates/x/src/lib.rs"));
    let findings = super::lint_tree(&place, "", None, &BTreeSet::new());

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule, "unparsed");
}

#[test]
fn broken_code_parses_into_errors_not_into_unparsed() {
    let findings = lint_text("fn f( { !! }\n");

    assert!(
        findings.iter().all(|finding| finding.rule != "unparsed"),
        "error nodes are no missing tree"
    );
}

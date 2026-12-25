//! The rules. Each module checks one rule and reports under its name.

mod artifacts;
mod blank_before;
mod blocking_in_async;
mod bounds_on_type;
mod catch_unwind;
mod comment_lines;
mod comment_style;
mod commented_code;
mod deref_inheritance;
mod doc_restating;
pub mod domain_registered;
mod filler;
mod getter_prefix;
mod glob_reexport;
mod no_shell_command;
mod program_path;
mod refused;
mod restating;
mod scroll_bars;
mod semicolon;
mod separate;
mod string_error;
mod sudo_once;
#[cfg(test)]
mod tests;
mod tests_in_file;
mod unbounded_channel;
mod unparsed;
mod variant_label;

use std::collections::BTreeSet;
use std::path::Path;

use tree_sitter::Tree;

use crate::finding::{Finding, apply_allows};
use crate::source::{Place, Source, parse};

/// Every rule with a check of its own, under the name it reports. [`refused`]
/// holds the others.
const RULES: [(&str, Check); 25] = [
    (artifacts::RULE, |input, found| {
        artifacts::check(input.source, found);
    }),
    (blank_before::RULE, |input, found| {
        blank_before::check(input.source, found);
    }),
    (blocking_in_async::RULE, |input, found| {
        blocking_in_async::check(input.source, input.place, found);
    }),
    (bounds_on_type::RULE, |input, found| {
        bounds_on_type::check(input.source, input.place, found);
    }),
    (catch_unwind::RULE, |input, found| {
        catch_unwind::check(input.source, input.place, found);
    }),
    (comment_lines::RULE, |input, found| {
        comment_lines::check(input.source, found);
    }),
    (comment_style::RULE, |input, found| {
        comment_style::check(input.source, found);
    }),
    (commented_code::RULE, |input, found| {
        commented_code::check(input.source, found);
    }),
    (deref_inheritance::RULE, |input, found| {
        deref_inheritance::check(input.source, input.place, found);
    }),
    (doc_restating::RULE, |input, found| {
        doc_restating::check(input.source, found);
    }),
    (domain_registered::RULE, |input, found| {
        domain_registered::check(input.source, input.place, input.domains, found);
    }),
    (filler::RULE, |input, found| {
        filler::check(input.source, found);
    }),
    (getter_prefix::RULE, |input, found| {
        getter_prefix::check(input.source, input.place, found);
    }),
    (glob_reexport::RULE, |input, found| {
        glob_reexport::check(input.source, input.place, found);
    }),
    (no_shell_command::RULE, |input, found| {
        no_shell_command::check(input.source, input.place, found);
    }),
    (program_path::RULE, |input, found| {
        program_path::check(input.source, input.place, found);
    }),
    (restating::RULE, |input, found| {
        restating::check(input.source, found);
    }),
    (scroll_bars::RULE, |input, found| {
        scroll_bars::check(input.source, input.place, found);
    }),
    (semicolon::RULE, |input, found| {
        semicolon::check(input.source, found);
    }),
    (separate::RULE, |input, found| {
        separate::check(input.source, found);
    }),
    (string_error::RULE, |input, found| {
        string_error::check(input.source, input.place, found);
    }),
    (sudo_once::RULE, |input, found| {
        sudo_once::check(input.source, input.place, found);
    }),
    (tests_in_file::RULE, |input, found| {
        tests_in_file::check(input.source, input.place, found);
    }),
    (unbounded_channel::RULE, |input, found| {
        unbounded_channel::check(input.source, input.place, found);
    }),
    (variant_label::RULE, |input, found| {
        variant_label::check(input.source, found);
    }),
];

/// Names a finding reports under without a check in [`RULES`]: a file
/// without a tree and the allow directives themselves.
const OTHER_NAMES: [&str; 3] = [
    unparsed::RULE,
    crate::finding::WITHOUT_REASON,
    crate::finding::UNKNOWN_RULE,
];

/// The most characters of comment text a message quotes.
const EXCERPT_CHARS: usize = 50;
const ELLIPSIS: &str = "...";

struct Input<'a> {
    source: &'a Source<'a>,
    place: &'a Place<'a>,
    domains: &'a BTreeSet<String>,
}

type Check = fn(&Input<'_>, &mut Vec<Finding>);

/// Every finding in `text`, the file at `path`, after allow directives.
#[cfg(test)]
pub fn lint_file(path: &Path, text: &str) -> Vec<Finding> {
    lint_file_in(path, text, &BTreeSet::new())
}

/// [`lint_file`] in a tree whose `domains::all()` registers `domains`.
pub fn lint_file_in(path: &Path, text: &str, domains: &BTreeSet<String>) -> Vec<Finding> {
    lint_tree(&Place::new(path), text, parse(text).as_ref(), domains)
}

/// The findings of a file in no folder the place rules know.
#[cfg(test)]
pub fn lint_text(text: &str) -> Vec<Finding> {
    lint_file(Path::new("lib.rs"), text)
}

fn lint_tree(
    place: &Place<'_>,
    text: &str,
    tree: Option<&Tree>,
    domains: &BTreeSet<String>,
) -> Vec<Finding> {
    let Some(tree) = tree else {
        return vec![unparsed::missing()];
    };

    let source = Source::new(text, tree);
    let input = Input {
        source: &source,
        place,
        domains,
    };

    let mut findings = Vec::new();

    for (name, check) in RULES {
        let before = findings.len();
        check(&input, &mut findings);

        // An allow directive finds a rule by its table name alone.
        debug_assert!(
            findings
                .iter()
                .skip(before)
                .all(|finding| finding.rule == name),
            "{name} reports under another name"
        );
    }

    refused::check(&source, place, &mut findings);
    apply_allows(&source, findings)
}

/// Every name an allow directive may give.
pub fn names() -> impl Iterator<Item = &'static str> {
    RULES
        .iter()
        .map(|(name, _)| *name)
        .chain(refused::names())
        .chain(OTHER_NAMES)
}

/// Comment text on one line, every run of blanks one space.
fn flatten(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn excerpt(text: &str) -> String {
    let flat = flatten(text);
    if flat.chars().count() <= EXCERPT_CHARS {
        return flat;
    }

    let short: String = flat.chars().take(EXCERPT_CHARS - ELLIPSIS.len()).collect();
    format!("{short}{ELLIPSIS}")
}

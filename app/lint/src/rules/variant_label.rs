//! `no-variant-label`: a comment that names an escape or match
//! variant in backticks without giving a reason.

use std::sync::LazyLock;

use regex::Regex;

use super::{excerpt, flatten};
use crate::finding::Finding;
use crate::pattern::re;
use crate::source::{Source, Unit};
use crate::words::WHY_WORDS;

pub(super) const RULE: &str = "no-variant-label";

static VARIANT: LazyLock<Regex> = LazyLock::new(|| re("`([^`]*)`"));

pub fn check(source: &Source<'_>, findings: &mut Vec<Finding>) {
    for unit in source.units() {
        if !unit.is_prose() {
            continue;
        }

        let text = flatten(&unit.text());
        if !VARIANT.is_match(&text) || WHY_WORDS.is_match(&text) {
            continue;
        }

        if !Source::in_block(unit.first().node) {
            continue;
        }

        if !names_the_arm_below(source, &unit, &text) {
            continue;
        }

        findings.push(
            Finding::new(
                unit.start(),
                RULE,
                format!(
                    "Comment \"{}\" labels a variant the arm names.",
                    excerpt(&text)
                ),
                "Backticked variant names restate the match arm and go stale when the arm changes.",
            )
            .fix("Delete it, or rewrite to the reason the variant needs special handling."),
        );
    }
}

/// A backticked name that is a token of the next line's arm pattern, such as
/// `K` above `'K' =>` or `Kind::Erase` above `Kind::Erase =>`.
fn names_the_arm_below(source: &Source<'_>, unit: &Unit<'_, '_>, text: &str) -> bool {
    let Some(pattern) = Source::documented_item(unit)
        .filter(|node| node.kind() == "match_arm")
        .filter(|node| node.start_position().row == unit.last().end.row + 1)
        .and_then(|arm| arm.child_by_field_name("pattern"))
    else {
        return false;
    };

    let within = pattern.start_position()..pattern.end_position();
    VARIANT.captures_iter(text).any(|names| {
        names.get(1).is_some_and(|name| {
            let last = name.as_str().rsplit("::").next().unwrap_or_default();
            source
                .leaves
                .iter()
                .filter(|leaf| within.contains(&leaf.at))
                .any(|leaf| leaf.text.trim_matches(['\'', '"']) == last)
        })
    })
}

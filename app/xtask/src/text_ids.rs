//! `text-ids`: every text id written out in a lookup or in a function named
//! `…_id` or `…_ids` has an English text. A mistyped one compiles and shows
//! as the raw id in the window.
//!
//! An id that reaches the lookup through a variable, a field, a constant,
//! another function's parameter or a function of another name is not seen.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::Context as _;
use regex::Regex;

use crate::icons::files_below;
use crate::translations::messages;
use crate::{ENGLISH, Failure, LOCALES_DIR, regex, root};

/// A lookup with its id behind the context or the language, or first, as
/// the closures over a lookup take it. The id is a literal or the branches
/// of an `if` or `match`, without the condition.
static LOOKUP: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r#"(?x) \b text(?:_or|_with)?(?:_in)? \( \s*
        (?: (?: [^,()"] | \([^()"]*\) )* , \s* )?
        (?: (?:if|match)\b [^{]* )?
        ( "[^"\\]*"
        | \{ (?: [^{}] | \{[^{}]*\} )* \} (?: \s* else\b [^{]* \{ [^{}]* \} )* )"#,
    )
});

/// The head of a function that returns text ids and says so in its name:
/// one `_id`, or `_ids` as a tuple, an array or a struct named `…Ids`.
static ID_FUNCTION: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?m)^( *)[^/\n]*\bfn \w*_ids?\([^{;]*-> (?:[^{\n]*&'static str[^{\n]*|\w*Ids) \{\n")
});

static LITERAL: LazyLock<Regex> = LazyLock::new(|| regex(r#""([^"\\]*)""#));

pub fn text_ids() -> Result<String, Failure> {
    let known = english_ids()?;
    let mut count = 0;
    let mut problems = Vec::new();

    for (path, source) in texts("app", "rs")?.iter().chain(&texts("crates", "rs")?) {
        if is_test(path) {
            continue;
        }

        let used = used(source);
        count += used.len();
        problems.extend(missing(path, &used, &known));
    }

    if problems.is_empty() {
        Ok(format!(
            "{count} text ids written out in a lookup or an `_id` function have an English text"
        ))
    } else {
        Err(Failure::Problems(problems))
    }
}

fn english_ids() -> anyhow::Result<BTreeSet<String>> {
    let mut ids = BTreeSet::new();

    for (path, text) in texts(&format!("{LOCALES_DIR}/{ENGLISH}"), "ftl")? {
        let found = messages(&text).with_context(|| path.display().to_string())?;
        ids.extend(found.into_iter().map(|message| message.id));
    }

    Ok(ids)
}

/// The path from the repository root and the text of every file below
/// `folder` with this `ending`.
fn texts(folder: &str, ending: &str) -> anyhow::Result<Vec<(PathBuf, String)>> {
    files_below(&root().join(folder))
        .with_context(|| format!("cannot read {folder}"))?
        .iter()
        .filter(|path| path.extension().is_some_and(|found| found == ending))
        .map(|path| {
            let shown = path.strip_prefix(root())?.to_path_buf();
            let text = fs::read_to_string(path)
                .with_context(|| format!("cannot read {}", shown.display()))?;

            Ok((shown, text))
        })
        .collect()
}

/// Tests look up ids that do not exist on purpose.
fn is_test(path: &Path) -> bool {
    path.iter()
        .any(|part| part == "tests" || part == "tests.rs")
}

/// The text ids written out in `source`, each with its line.
fn used(source: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();

    // Other modules have functions named `text` of their own.
    let looks_up = ["i18n", "Why::text", "Text<'_>"];
    if looks_up.iter().any(|name| source.contains(name)) {
        for id in LOOKUP.captures_iter(source).filter_map(|call| call.get(1)) {
            found.extend(ids(id.as_str(), id.start()));
        }
    }

    for head in ID_FUNCTION.captures_iter(source) {
        let start = head.get_match().end();
        let end = format!("\n{}}}", &head[1]);
        let rest = source.get(start..).unwrap_or_default();
        let body = rest.split(&end).next().unwrap_or_default();
        found.extend(ids(body, start));
    }

    found
        .into_iter()
        .map(|(at, id)| {
            let breaks = source.bytes().take(at).filter(|byte| *byte == b'\n');
            (breaks.count() + 1, id)
        })
        .collect()
}

/// The literals in the part of a source that begins at `start`, each with
/// its place in the source.
fn ids(part: &str, start: usize) -> impl Iterator<Item = (usize, &str)> {
    LITERAL
        .captures_iter(part)
        .filter_map(|found| found.get(1))
        .map(move |id| (start + id.start(), id.as_str()))
}

fn missing(path: &Path, used: &[(usize, &str)], known: &BTreeSet<String>) -> Vec<String> {
    used.iter()
        .filter(|(_, id)| !known.contains(*id))
        .map(|(line, id)| {
            format!(
                "{}:{line}: no English text has the id `{id}`",
                path.display()
            )
        })
        .collect()
}

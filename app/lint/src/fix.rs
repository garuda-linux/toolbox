//! `--fix`: writes the blank lines that findings ask for.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::Context as _;
use toolbox_fs::{Mode, Permissions, Replace};

use crate::finding::Finding;
use crate::source::parse;

/// `text` with the blank lines `findings` ask for, `None` when they ask for
/// none.
pub fn with_blank_lines(text: &str, findings: &[Finding]) -> Option<String> {
    let rows: BTreeSet<usize> = findings
        .iter()
        .filter(|finding| finding.blank_above)
        .map(|finding| finding.at.row)
        .collect();

    if rows.is_empty() {
        return None;
    }

    let mut fixed = String::with_capacity(text.len() + 2 * rows.len());

    for (row, line) in text.split_inclusive('\n').enumerate() {
        if rows.contains(&row) {
            let crlf = fixed.ends_with("\r\n");
            fixed.push_str(if crlf { "\r\n" } else { "\n" });
        }

        fixed.push_str(line);
    }

    Some(fixed)
}

/// Why the file at `path`, read as `text`, must not be written. Without a
/// whole tree a finding may stand inside a string.
pub fn obstacle(path: &Path, text: &str) -> anyhow::Result<Option<&'static str>> {
    if parse(text).is_none_or(|tree| tree.root_node().has_error()) {
        return Ok(Some("it does not parse"));
    }

    let now = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    Ok((now != text.as_bytes()).then_some("it changed meanwhile"))
}

/// Replaces the file in one step and keeps its mode. A symlink stays, its
/// target changes.
pub fn write(path: &Path, text: &str) -> anyhow::Result<()> {
    let new_file = Permissions::Umask(Mode::from_raw_mode(0o666));

    path.canonicalize()
        .and_then(|target| {
            let how = Replace::new(new_file).keeping_mode();
            toolbox_fs::replace(&target, text.as_bytes(), &how)
        })
        .with_context(|| format!("cannot write {}", path.display()))?
        .synced()
        .with_context(|| format!("wrote {} but cannot sync its folder", path.display()))?;

    Ok(())
}

//! KDE style INI files (`[Group]` lines, `key=value` entries, `#`
//! comments). [`set`] changes one key and keeps every other byte of the
//! file as it was.

#[cfg(test)]
mod tests;

use crate::lines::push_line;

/// Every entry as `(group, key, value)` in file order. A nested header
/// (`[Colors:Window][Inactive]`) is one group and a localised key
/// (`Name[de]`) one key, so neither mixes with the plain ones.
pub fn entries(text: &str) -> impl Iterator<Item = (&str, &str, &str)> {
    let mut group = "";
    text.lines().filter_map(move |line| {
        if let Some(name) = header(line) {
            group = name;
            return None;
        }

        let (key, value) = entry(line)?;
        Some((group, key, value))
    })
}

/// The value of `key` in `group`. A group may appear more than once and a
/// later entry wins, as `KConfig` reads it.
pub fn value<'text>(text: &'text str, group: &str, key: &str) -> Option<&'text str> {
    entries(text)
        .filter(|&(in_group, name, _)| in_group == group && name == key)
        .last()
        .map(|(_, _, found)| found)
}

/// `text` with `key=value` in `group`. Existing entries of the key in the
/// group are replaced in place. Without one the entry goes after the
/// group's last line, and without the group a new group is appended.
pub fn set(text: &str, group: &str, key: &str, value: &str) -> String {
    let entry = format!("{key}={value}");
    let mut out = String::with_capacity(text.len() + entry.len() + group.len() + 4);
    let mut in_group = false;
    let mut replaced = false;
    let mut group_end = None;

    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\n', '\r']);
        let ending = line.strip_prefix(content).unwrap_or_default();

        match header(content) {
            Some(name) => {
                in_group = name == group;
                out.push_str(line);
            }
            None if in_group && entry_value(content, key).is_some() => {
                out.push_str(&entry);
                out.push_str(ending);
                replaced = true;
            }
            None => out.push_str(line),
        }

        if in_group && !content.trim().is_empty() {
            group_end = Some(out.len());
        }
    }

    if !replaced {
        add(&mut out, group_end, group, &entry);
    }

    out
}

/// Puts `entry` at `group_end`, or appends the group with it after a blank
/// line.
fn add(out: &mut String, group_end: Option<usize>, group: &str, entry: &str) {
    if let Some(end) = group_end {
        let after_newline = out.get(..end).is_some_and(|before| before.ends_with('\n'));
        let separator = if after_newline { "" } else { "\n" };

        out.insert_str(end, &format!("{separator}{entry}\n"));
        return;
    }

    if !out.is_empty() && !out.ends_with("\n\n") {
        push_line(out, "");
    }

    push_line(out, &format!("[{group}]"));
    push_line(out, entry);
}

fn header(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']')
}

/// The key and value of a `key=value` line, blanks around both trimmed.
fn entry(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start();

    if line.starts_with('#') {
        return None;
    }

    let (name, value) = line.split_once('=')?;

    Some((name.trim_end(), value.trim()))
}

fn entry_value<'line>(line: &'line str, key: &str) -> Option<&'line str> {
    entry(line)
        .filter(|&(name, _)| name == key)
        .map(|(_, value)| value)
}

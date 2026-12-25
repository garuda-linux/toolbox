//! `manifests-check`: where the dependencies in the `Cargo.toml` files come
//! from, which features they bring and which crate may link which. A crate that keeps its default
//! features carries the reason in the comment above its entry, as the
//! workspace writes one for any other feature:
//!
//! ```toml
//! # `default-features`: the window needs all of them.
//! egui = "0.38"
//! ```

mod links;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use anyhow::Context as _;
use toml::de::{DeTable, DeValue};

use crate::{Failure, root};

const MANIFEST: &str = "Cargo.toml";
const DEPENDENCIES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];
const REASON: &str = "`default-features`:";

/// Crates the language or its standard library replaced.
const REPLACED: [(&str, &str); 3] = [
    (
        "async-trait",
        "an `async fn` in the trait, or a boxed future",
    ),
    ("lazy_static", "`std::sync::LazyLock`"),
    ("once_cell", "`std::sync::LazyLock` or `OnceLock`"),
];

/// One dependency of a manifest: `name = "1"`, `name = { .. }` or a table.
struct Entry<'t> {
    name: &'t str,
    value: &'t DeValue<'t>,
    /// The row of its name, from 0.
    row: usize,
}

impl Entry<'_> {
    fn field(&self, name: &str) -> Option<&DeValue<'_>> {
        self.value.as_table()?.get(name).map(toml::Spanned::get_ref)
    }

    fn is(&self, name: &str, wanted: bool) -> bool {
        self.field(name).and_then(DeValue::as_bool) == Some(wanted)
    }

    /// The crate's own name, also when the entry renames it.
    fn package(&self) -> &str {
        self.field("package")
            .and_then(DeValue::as_str)
            .unwrap_or(self.name)
    }

    /// The problem behind its row, which puts the report in file order.
    fn problem(&self, problem: &str) -> (usize, String) {
        let line = self.row + 1;
        (self.row, format!("{line}: `{}` {problem}", self.name))
    }
}

pub fn manifests_check() -> Result<String, Failure> {
    let manifests = read_all()?;
    let mut problems = Vec::new();

    for (shown, text) in &manifests {
        let found = check(text).with_context(|| format!("cannot parse {}", shown.display()))?;

        problems.extend(
            found
                .into_iter()
                .map(|problem| format!("{}:{problem}", shown.display())),
        );
    }

    problems.extend(links::check(&links::members(&manifests)?));

    if problems.is_empty() {
        Ok(format!(
            "the dependencies of {} manifests follow the rules",
            manifests.len()
        ))
    } else {
        Err(Failure::Problems(problems))
    }
}

/// The path from the repository root and the text of every manifest, the
/// workspace's own first.
fn read_all() -> anyhow::Result<Vec<(PathBuf, String)>> {
    folders()?
        .iter()
        .map(|folder| {
            let shown = folder.join(MANIFEST);
            let text = std::fs::read_to_string(root().join(&shown))
                .with_context(|| format!("cannot read {}", shown.display()))?;

            Ok((shown, text))
        })
        .collect()
}

/// The folder of every manifest, relative to the repository root: the
/// workspace's own and those its `members` name.
fn folders() -> anyhow::Result<Vec<PathBuf>> {
    let text = std::fs::read_to_string(root().join(MANIFEST)).context("cannot read Cargo.toml")?;
    let workspace: toml::Table = text.parse().context("cannot parse Cargo.toml")?;
    let members = workspace
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(toml::Value::as_array)
        .context("Cargo.toml has no workspace members")?;

    let mut folders = vec![PathBuf::new()];
    for member in members.iter().filter_map(toml::Value::as_str) {
        let Some(parent) = member.strip_suffix("/*") else {
            folders.push(PathBuf::from(member));
            continue;
        };

        let entries = root()
            .join(parent)
            .read_dir()
            .with_context(|| format!("cannot read {parent}"))?;

        for entry in entries {
            let folder = PathBuf::from(parent).join(entry?.file_name());
            if root().join(&folder).join(MANIFEST).is_file() {
                folders.push(folder);
            }
        }
    }

    folders.sort();
    Ok(folders)
}

/// The problems of one manifest in file order, each starting with its line.
fn check(text: &str) -> Result<Vec<String>, toml::de::Error> {
    let manifest = DeTable::parse(text)?;
    let manifest = manifest.get_ref();
    let mut problems = Vec::new();

    let shared = shared_entries(text, manifest);

    for entry in &shared {
        let external = entry.field("path").is_none();
        if external && !entry.is("default-features", false) && !has_reason(text, entry.row) {
            problems.push(entry.problem(&format!(
                "takes its default features: set `default-features = false` and name the features it needs, or write the reason above it as \"# {REASON} ..\""
            )));
        }
    }

    let own = own_entries(text, manifest, &DEPENDENCIES);

    for entry in own.iter().filter(|entry| !entry.is("workspace", true)) {
        problems.push(entry.problem(
            "names its own source: put it into `[workspace.dependencies]` and take it with `workspace = true`",
        ));
    }

    for entry in shared.iter().chain(&own) {
        for (_, instead) in REPLACED.iter().filter(|(name, _)| *name == entry.package()) {
            problems.push(entry.problem(&format!("is no longer needed: use {instead}")));
        }
    }

    problems.sort();
    Ok(problems.into_iter().map(|(_, problem)| problem).collect())
}

/// What `[workspace.dependencies]` names.
fn shared_entries<'t>(text: &str, manifest: &'t DeTable<'t>) -> Vec<Entry<'t>> {
    table(manifest, "workspace")
        .and_then(|workspace| table(workspace, "dependencies"))
        .map(|dependencies| entries(text, dependencies))
        .unwrap_or_default()
}

/// What the tables `kinds` name, those of a target too.
fn own_entries<'t>(text: &str, manifest: &'t DeTable<'t>, kinds: &[&str]) -> Vec<Entry<'t>> {
    let targets = table(manifest, "target")
        .into_iter()
        .flat_map(DeTable::values)
        .filter_map(|target| target.get_ref().as_table());

    core::iter::once(manifest)
        .chain(targets)
        .flat_map(|holder| kinds.iter().filter_map(|kind| table(holder, kind)))
        .flat_map(|dependencies| entries(text, dependencies))
        .collect()
}

fn table<'t>(parent: &'t DeTable<'t>, name: &str) -> Option<&'t DeTable<'t>> {
    parent.get(name)?.get_ref().as_table()
}

fn entries<'t>(text: &str, dependencies: &'t DeTable<'t>) -> Vec<Entry<'t>> {
    dependencies
        .iter()
        .map(|(name, value)| Entry {
            name: name.get_ref(),
            value: value.get_ref(),
            row: text
                .get(..name.span().start)
                .map_or(0, |before| before.matches('\n').count()),
        })
        .collect()
}

/// Whether the comment that ends right above `row` says why the entry keeps
/// its default features.
fn has_reason(text: &str, row: usize) -> bool {
    let above: Vec<&str> = text.lines().take(row).collect();

    above
        .iter()
        .rev()
        .map_while(|line| line.strip_prefix('#'))
        .filter_map(|comment| comment.trim().strip_prefix(REASON))
        .any(|reason| !reason.is_empty())
}

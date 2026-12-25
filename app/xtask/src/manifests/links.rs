//! What each crate may link: the link rules and the "Must not" links of
//! `docs/agents/architecture.md`. Dev-dependencies are free. What an outside
//! crate links itself is out of sight.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use toml::de::{DeTable, DeValue};

use super::{own_entries, shared_entries, table};

const SHIPPED: [&str; 2] = ["dependencies", "build-dependencies"];

/// Every crate of the workspace, sorted. [`HOLDERS`] also binds a free one.
const ROWS: [Row; 28] = [
    Row::only("toolbox-appmenu", &[]),
    Row::free("toolbox-aur"),
    Row::only("toolbox-cache", &["toolbox-fs", "toolbox-https"]),
    Row::free("toolbox-catalog"),
    Row::free("toolbox-cli"),
    Row::free("toolbox-commands"),
    Row::free("toolbox-config"),
    Row::free("toolbox-core"),
    Row {
        // The derive crates of the workspace but `thiserror`.
        without: &["clap", "serde", "strum"],
        ..Row::free("toolbox-exec")
    },
    Row {
        outside: Some(&["rustix"]),
        ..Row::only("toolbox-fs", &[])
    },
    Row::free("toolbox-gui"),
    Row::free("toolbox-gui-kit"),
    Row::free("toolbox-guide"),
    Row {
        never: &["toolbox-state"],
        ..Row::only("toolbox-helper", &["toolbox-exec", "toolbox-plan"])
    },
    Row::only("toolbox-https", &[]),
    Row::free("toolbox-instance"),
    Row::free("toolbox-lint"),
    Row::free("toolbox-log"),
    Row::free("toolbox-news"),
    Row::free("toolbox-plan"),
    Row::free("toolbox-privatebin"),
    Row::only("toolbox-pty", &[]),
    Row::free("toolbox-services"),
    Row::free("toolbox-state"),
    Row {
        never: &["toolbox-https", "toolbox-log", "toolbox-privatebin"],
        ..Row::free("toolbox-system")
    },
    Row::free("toolbox-terminal"),
    Row {
        outside: Some(&["serde", "strum"]),
        ..Row::only("toolbox-text", &[])
    },
    Row::free("toolbox-xtask"),
];

/// Packages and the only crates that link them. The kit is the window's
/// alone, so egui reaches no other crate through it.
const HOLDERS: [(&[&str], &[&str]); 4] = [
    (
        &[
            "ecolor",
            "eframe",
            "egui",
            "egui-wgpu",
            "egui-winit",
            "egui_extras",
            "egui_kittest",
            "emath",
            "epaint",
        ],
        &["toolbox-gui", "toolbox-gui-kit"],
    ),
    (&["toolbox-gui-kit"], &["toolbox-gui"]),
    (&["rustls", "ureq"], &["toolbox-https"]),
    (
        &[
            "toolbox-gui",
            "toolbox-helper",
            "toolbox-lint",
            "toolbox-xtask",
        ],
        &[],
    ),
];

struct Row {
    name: &'static str,
    /// The only workspace crates it links itself, `None` for any.
    own: Option<&'static [&'static str]>,
    /// The only outside crates it links itself, `None` for any.
    outside: Option<&'static [&'static str]>,
    /// What it does not link itself.
    without: &'static [&'static str],
    /// The workspace crates it does not link through others either.
    never: &'static [&'static str],
}

/// A crate of the workspace and what its build links.
pub(super) struct Member {
    manifest: PathBuf,
    name: String,
    links: Vec<Link>,
}

struct Link {
    package: String,
    line: usize,
}

impl Row {
    const fn free(name: &'static str) -> Self {
        Self {
            name,
            own: None,
            outside: None,
            without: &[],
            never: &[],
        }
    }

    const fn only(name: &'static str, own: &'static [&'static str]) -> Self {
        let mut row = Self::free(name);
        row.own = Some(own);
        row
    }

    fn may_link(&self, package: &str) -> bool {
        let listed = if package.starts_with("toolbox-") {
            self.own
        } else {
            self.outside
        };

        let held_by_others = HOLDERS.iter().any(|(packages, holders)| {
            packages.contains(&package) && !holders.contains(&self.name)
        });

        listed.is_none_or(|listed| listed.contains(&package))
            && !self.without.contains(&package)
            && !held_by_others
    }
}

/// The crates of `manifests`, the first of which is the workspace's own.
pub(super) fn members(manifests: &[(PathBuf, String)]) -> anyhow::Result<Vec<Member>> {
    let ((_, shared), crates) = manifests.split_first().context("no manifest")?;
    let workspace = DeTable::parse(shared).context("cannot parse the workspace")?;
    let packages: BTreeMap<String, String> = shared_entries(shared, workspace.get_ref())
        .iter()
        .map(|entry| (entry.name.to_owned(), entry.package().to_owned()))
        .collect();

    crates
        .iter()
        .map(|(manifest, text)| {
            member(manifest, text, &packages)
                .with_context(|| format!("cannot read the links of {}", manifest.display()))
        })
        .collect()
}

fn member(
    manifest: &Path,
    text: &str,
    packages: &BTreeMap<String, String>,
) -> anyhow::Result<Member> {
    let parsed = DeTable::parse(text)?;
    let name = table(parsed.get_ref(), "package")
        .and_then(|package| package.get("name"))
        .and_then(|name| DeValue::as_str(name.get_ref()))
        .context("no package name")?;

    let links = own_entries(text, parsed.get_ref(), &SHIPPED)
        .iter()
        .map(|entry| Link {
            package: packages
                .get(entry.name)
                .map_or_else(|| entry.package().to_owned(), Clone::clone),
            line: entry.row + 1,
        })
        .collect();

    Ok(Member {
        manifest: manifest.to_owned(),
        name: name.to_owned(),
        links,
    })
}

/// The links no rule allows, and the crates without a row.
pub(super) fn check(members: &[Member]) -> Vec<String> {
    let links: BTreeMap<&str, &[Link]> = members
        .iter()
        .map(|member| (member.name.as_str(), member.links.as_slice()))
        .collect();

    let mut problems = Vec::new();

    for Member {
        manifest,
        name,
        links: own,
    } in members
    {
        let shown = manifest.display();
        let Some(row) = ROWS.iter().find(|row| row.name == name) else {
            problems.push(format!(
                "{shown}:1: `{name}` has no link rule: add its row to `ROWS` in `app/xtask/src/manifests/links.rs`"
            ));
            continue;
        };

        for Link { package, line } in own {
            if !row.may_link(package) {
                problems.push(format!(
                    "{shown}:{line}: `{package}` is no crate `{name}` may link: see \"Link rules\" in `docs/agents/architecture.md`"
                ));
            }

            let brought = brought_by(package, &links);
            for never in row.never.iter().filter(|never| brought.contains(*never)) {
                problems.push(format!(
                    "{shown}:{line}: `{package}` brings `{never}`, which `{name}` may not link"
                ));
            }
        }
    }

    problems
}

/// `package` and all it links through the crates of the workspace.
fn brought_by<'m>(package: &'m str, links: &BTreeMap<&str, &'m [Link]>) -> BTreeSet<&'m str> {
    let mut brought = BTreeSet::new();
    let mut due = vec![package];

    while let Some(next) = due.pop() {
        if brought.insert(next) {
            let further = links.get(next).copied().unwrap_or_default();
            due.extend(further.iter().map(|link| link.package.as_str()));
        }
    }

    brought
}

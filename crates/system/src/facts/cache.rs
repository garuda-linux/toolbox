//! What the clean-up of pacman's package cache frees: all that
//! `paccache -ruk0` and `paccache -rk1` delete after each other.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use toolbox_plan::PackageName;

use crate::error::{ProbeError, from_io};

const PACKAGE_SUFFIX: &str = ".pkg.tar";
const SIGNATURE_SUFFIX: &str = ".sig";

/// What `paccache` groups by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Group<'a> {
    name: &'a str,
    arch: &'a str,
}

/// The parts of `<name>-<epoch:pkgver-pkgrel>-<arch>.pkg.tar.zst`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cached<'a> {
    group: Group<'a>,
    version: &'a str,
}

/// The bytes a clean-up of `folder` frees. Counting more would leave Home
/// with a size no clean-up brings down.
///
/// # Errors
///
/// When `folder` cannot be listed.
pub fn freed(folder: &Path, installed: &BTreeSet<PackageName>) -> Result<u64, ProbeError> {
    let entries = fs::read_dir(folder).map_err(|error| from_io(folder.display(), error))?;

    let sizes: BTreeMap<String, u64> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            // toolbox-lint: allow(lost-read-error) It was listed a moment ago, so it is gone since and frees nothing.
            let metadata = entry.metadata().ok()?;
            metadata.is_file().then_some((name, metadata.len()))
        })
        .collect();

    let mut groups: BTreeMap<Group<'_>, Vec<(&str, u64)>> = BTreeMap::new();

    for (file, size) in &sizes {
        if let Some(Cached { group, version }) = cached(file) {
            let signature = sizes.get(&format!("{file}{SIGNATURE_SUFFIX}"));
            let bytes = size + signature.copied().unwrap_or_default();
            groups.entry(group).or_default().push((version, bytes));
        }
    }

    Ok(groups
        .iter()
        .map(|(group, versions)| freed_of(group, versions, installed))
        .sum())
}

fn freed_of(group: &Group<'_>, versions: &[(&str, u64)], installed: &BTreeSet<PackageName>) -> u64 {
    let all: u64 = versions.iter().map(|(_, bytes)| bytes).sum();
    let kept = versions
        .iter()
        .max_by(|(one, _), (other, _)| alpm::vercmp(*one, *other))
        .filter(|_| {
            installed
                .iter()
                .any(|package| package.as_str() == group.name)
        })
        .map_or(0, |(_, bytes)| *bytes);

    all - kept
}

/// `None` for a signature and for every file that is no package.
fn cached(file: &str) -> Option<Cached<'_>> {
    if file.ends_with(SIGNATURE_SUFFIX) {
        return None;
    }

    let (stem, _compression) = file.rsplit_once(PACKAGE_SUFFIX)?;
    let (package, arch) = stem.rsplit_once('-')?;
    let (unreleased, release) = package.rsplit_once('-')?;
    let (name, number) = unreleased.rsplit_once('-')?;
    let version = package.get(name.len() + 1..)?;

    [name, number, release, arch]
        .iter()
        .all(|part| !part.is_empty())
        .then_some(Cached {
            group: Group { name, arch },
            version,
        })
}

//! `icons-check`: every icon name the catalogs give the theme exists in
//! Breeze. A missing name draws a fallback or a look-alike from another
//! set, which reads as a broken icon.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::{fs, io};

use regex::Regex;

use crate::{Failure, catalogs, regex, root};

/// What a theme name looks like. Files, addresses and sentences do not.
static THEME_NAME: LazyLock<Regex> = LazyLock::new(|| regex("^[a-z][a-z0-9-]*[a-z0-9]$"));

static CATALOG_ICON: LazyLock<Regex> =
    LazyLock::new(|| regex(r#"^\s*(?:icon|glyph)\s*=\s*"([^"]*)""#));

/// The theme names of a catalog file, its `icon` and `glyph` lines: an
/// `icon` with a file ending names a file of the app instead.
pub fn catalog_names(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| CATALOG_ICON.captures(line)?.get(1))
        .map(|name| name.as_str())
        .filter(|name| THEME_NAME.is_match(name))
        .map(ToOwned::to_owned)
        .collect()
}

fn files_below(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut folders = vec![dir.to_path_buf()];

    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let path = entry.path();

            if entry.file_type()?.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }

    files.sort();
    Ok(files)
}

/// # Errors
///
/// When a folder of the theme cannot be read.
pub fn theme_names(dir: &Path) -> io::Result<BTreeSet<String>> {
    Ok(files_below(dir)?
        .iter()
        .filter_map(|path| icon_stem(path))
        .collect())
}

fn icon_stem(path: &Path) -> Option<String> {
    let ending = path.extension()?.to_str()?;

    if !matches!(ending, "svg" | "svgz" | "png") {
        return None;
    }

    path.file_stem()?.to_str().map(ToOwned::to_owned)
}

pub fn check(used: &[(String, String)], theme: &BTreeSet<String>) -> Vec<String> {
    used.iter()
        .filter(|(_, name)| !theme.contains(name))
        .map(|(place, name)| format!("{place}: `{name}` is not in the Breeze icon theme"))
        .collect()
}

/// The Breeze folder: the argument, or the first `icons/breeze` of
/// `XDG_DATA_DIRS` (the dev shell has breeze-icons there).
fn theme_dir(theme: Option<PathBuf>) -> Result<PathBuf, Failure> {
    theme.map_or_else(
        || {
            std::env::var("XDG_DATA_DIRS")
                .unwrap_or_default()
                .split(':')
                .map(|dir| Path::new(dir).join("icons/breeze"))
                .find(|dir| dir.join("index.theme").is_file())
                .ok_or_else(|| {
                    Failure::Problems(vec![
                        "no Breeze icon theme in XDG_DATA_DIRS: run inside `nix develop` or pass its folder"
                            .to_owned(),
                    ])
                })
        },
        Ok,
    )
}

pub fn icons_check(theme: Option<PathBuf>) -> Result<String, Failure> {
    let theme_dir = theme_dir(theme)?;
    let names = theme_names(&theme_dir).map_err(|error| unreadable(&theme_dir, &error))?;
    let catalog = root().join(catalogs::SOURCE_DIR);
    let mut used = Vec::new();

    for file in files_below(&catalog).map_err(|error| unreadable(&catalog, &error))? {
        if file.extension().is_none_or(|ending| ending != "toml") {
            continue;
        }

        let shown = file
            .strip_prefix(&catalog)
            .unwrap_or(&file)
            .display()
            .to_string();

        let text = fs::read_to_string(&file)
            .map_err(|error| Failure::Problems(vec![format!("{shown}: {error}")]))?;

        used.extend(
            catalog_names(&text)
                .into_iter()
                .map(|name| (shown.clone(), name)),
        );
    }

    let missing = check(&used, &names);

    if missing.is_empty() {
        Ok(format!(
            "{} icon names are in the Breeze icon theme",
            used.len()
        ))
    } else {
        Err(Failure::Problems(missing))
    }
}

fn unreadable(dir: &Path, error: &io::Error) -> Failure {
    Failure::Problems(vec![format!("{}: {error}", dir.display())])
}

//! `toolbox-lint`: the comment and shape rules that clippy and rustfmt do
//! not cover, for Rust. Run it from the repository root (default folders
//! `app` and `crates`), or pass files and folders.

mod finding;
mod pattern;
mod rules;
mod source;
#[cfg(test)]
mod tests;
mod words;

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context as _;
use finding::Located;

const DEFAULT_ROOTS: [&str; 2] = ["app", "crates"];
const SKIPPED_DIRS: [&str; 4] = ["target", ".git", ".direnv", "node_modules"];

fn main() -> ExitCode {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let roots = if args.is_empty() {
        DEFAULT_ROOTS.iter().map(PathBuf::from).collect()
    } else {
        args
    };

    match run(&roots) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            // A closed stderr leaves nowhere to report the error.
            writeln!(std::io::stderr(), "toolbox-lint: {error:#}").ok();
            ExitCode::from(2)
        }
    }
}

fn run(roots: &[PathBuf]) -> anyhow::Result<usize> {
    let mut files = Vec::new();
    let repo = std::env::current_dir()
        .and_then(|folder| folder.canonicalize())
        .context("cannot read the folder")?;

    for root in roots {
        collect_files(root, &mut files, &repo)?;
    }

    files.sort();

    let registry = rules::domain_registered::REGISTRY;
    let registry_text =
        fs::read_to_string(registry).with_context(|| format!("cannot read {registry}"))?;

    let domains =
        rules::domain_registered::registered(&registry_text).map_err(anyhow::Error::msg)?;

    let mut out = std::io::stdout().lock();
    let mut count = 0;

    for path in &files {
        let text =
            fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;

        for finding in rules::lint_file_in(path, &text, &domains) {
            writeln!(
                out,
                "{}\n",
                Located {
                    path,
                    finding: &finding
                }
            )
            .context("cannot write the report")?;
            count += 1;
        }
    }

    writeln!(
        std::io::stderr(),
        "toolbox-lint: {count} findings in {} files",
        files.len()
    )
    .ok();
    Ok(count)
}

/// The `result` link that `nix build` leaves in the repository root points
/// at build output. A folder of that name anywhere else is source.
/// `repo` is canonical already.
fn is_build_result(child: &Path, repo: &Path) -> bool {
    child.file_name().is_some_and(|name| name == "result")
        && child
            .parent()
            .and_then(|parent| parent.canonicalize().ok())
            .is_some_and(|parent| parent == repo)
}

fn collect_files(path: &Path, files: &mut Vec<PathBuf>, repo: &Path) -> anyhow::Result<()> {
    if path.is_file() {
        if source::is_linted(path) {
            files.push(path.to_owned());
        }

        return Ok(());
    }

    let entries = fs::read_dir(path).with_context(|| format!("cannot read {}", path.display()))?;

    for entry in entries {
        let entry = entry.with_context(|| format!("cannot read {}", path.display()))?;
        let child = entry.path();
        let skipped = child
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| SKIPPED_DIRS.contains(&name))
            || is_build_result(&child, repo);

        if !skipped {
            collect_files(&child, files, repo)?;
        }
    }

    Ok(())
}

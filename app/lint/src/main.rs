//! `toolbox-lint`: the comment, shape and code rules that clippy and rustfmt do
//! not cover, for Rust. Run it from the repository root (default folders
//! `app` and `crates`), or pass files and folders. `--fix` first writes the
//! blank lines that `separate-statements` and `blank-before-comment` ask for.

mod finding;
mod fix;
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
use finding::{Finding, Located};

const DEFAULT_ROOTS: [&str; 2] = ["app", "crates"];

#[derive(Clone, Copy)]
enum Mode {
    Report,
    Fix,
}

fn main() -> ExitCode {
    let mut mode = Mode::Report;
    let mut roots = Vec::new();

    for arg in std::env::args_os().skip(1) {
        if arg == "--fix" {
            mode = Mode::Fix;
        } else {
            roots.push(PathBuf::from(arg));
        }
    }

    if roots.is_empty() {
        roots.extend(DEFAULT_ROOTS.map(PathBuf::from));
    }

    match run(&roots, mode) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            // A closed stderr leaves nowhere to report the error.
            writeln!(std::io::stderr(), "toolbox-lint: {error:#}").ok();

            ExitCode::from(2)
        }
    }
}

fn run(roots: &[PathBuf], mode: Mode) -> anyhow::Result<usize> {
    let mut files = Vec::new();
    let repo = std::env::current_dir()
        .and_then(|folder| folder.canonicalize())
        .context("cannot read the folder")?;

    for root in roots {
        collect_files(root, &mut files)?;
    }

    files.sort();

    let mut out = std::io::stdout().lock();
    let mut count = 0;

    for path in &files {
        for finding in lint(path, &repo, mode)? {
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

/// The findings of the file at `path`, after a fix those that are left.
fn lint(path: &Path, repo: &Path, mode: Mode) -> anyhow::Result<Vec<Finding>> {
    let text =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;

    let place = in_repo(path, repo);
    let findings = rules::lint_file(&place, &text);

    let fixed = match mode {
        Mode::Report => None,
        Mode::Fix => fix::with_blank_lines(&text, &findings),
    };

    let Some(fixed) = fixed else {
        return Ok(findings);
    };
    if let Some(reason) = fix::obstacle(path, &text)? {
        writeln!(
            std::io::stderr(),
            "toolbox-lint: {} is not fixed, {reason}",
            path.display()
        )
        .ok();

        return Ok(findings);
    }

    fix::write(path, &fixed)?;
    Ok(rules::lint_file(&place, &fixed))
}

/// `path` from the repository root, so a folder above the repository named
/// like one the place rules know does not count. A path outside it stays.
/// `repo` is canonical already.
fn in_repo(path: &Path, repo: &Path) -> PathBuf {
    path.canonicalize()
        .ok()
        .and_then(|full| full.strip_prefix(repo).ok().map(Path::to_path_buf))
        .unwrap_or_else(|| path.to_path_buf())
}

fn collect_files(path: &Path, files: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    if path.is_file() {
        if source::is_linted(path) {
            files.push(path.to_owned());
        }

        return Ok(());
    }

    let entries = fs::read_dir(path).with_context(|| format!("cannot read {}", path.display()))?;

    for entry in entries {
        let entry = entry.with_context(|| format!("cannot read {}", path.display()))?;
        collect_files(&entry.path(), files)?;
    }

    Ok(())
}

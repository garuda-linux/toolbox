//! `cli-docs [--check]`: the shell completion hooks and the man pages of
//! the one binary, the pages made from its arguments in `toolbox-cli`.
//! They are checked in under `data/cli/`, so packaging needs no build of
//! the app, and `--check` keeps them in step. A hook asks the installed
//! binary for its completions, which knows the names the system has now.
//! `garuda-toolbox completions <shell>` prints the same hook. `--check`
//! also holds the exit code table of the guide to the codes.

mod exits;
mod man;
#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::{fs, io};

use anyhow::Context as _;
use clap::CommandFactory as _;
use clap_complete::Shell;
use toolbox_cli::args::Cli;

use crate::{Failure, Mode, root, write_or_stale};

const DIR: &str = "data/cli";
const BIN: &str = "garuda-toolbox";

pub fn cli_docs(mode: Mode) -> Result<String, Failure> {
    if mode == Mode::Check {
        let guide = fs::read_to_string(root().join(exits::GUIDE))
            .with_context(|| format!("cannot read {}", exits::GUIDE))?;

        let drift = exits::drift(&guide);

        if !drift.is_empty() {
            return Err(Failure::Problems(drift));
        }
    }

    write_or_check(&root().join(DIR), mode)
}

/// Writes the files below `dir`, or with [`Mode::Check`] only compares them.
fn write_or_check(dir: &Path, mode: Mode) -> Result<String, Failure> {
    let generated = files()?;
    let extra = extra_files(dir, &generated)?;

    let mut stale = Vec::new();

    for path in &extra {
        let shown = path.display();
        match mode {
            Mode::Check => stale.push(format!(
                "{shown} is made by no command any more: run `cargo xtask cli-docs`"
            )),
            Mode::Write => {
                fs::remove_file(path).with_context(|| format!("cannot remove {shown}"))?;
            }
        }
    }

    for (name, text) in &generated {
        stale.extend(write_or_stale(&dir.join(name), text, mode, "cli-docs")?);
    }

    if !stale.is_empty() {
        return Err(Failure::Problems(stale));
    }

    Ok(format!(
        "{} command line files in {} are up to date",
        generated.len(),
        dir.display()
    ))
}

/// Without this, a file of a removed command would stay in the folder unseen.
fn extra_files(dir: &Path, made: &[(String, Vec<u8>)]) -> Result<Vec<PathBuf>, Failure> {
    let unlisted = || format!("cannot list {}", dir.display());

    let entries = match fs::read_dir(dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.with_context(unlisted)?,
    };

    let mut extra = Vec::new();
    for entry in entries {
        let entry = entry.with_context(unlisted)?;
        let name = entry.file_name();

        if !made
            .iter()
            .any(|(made_name, _)| OsStr::new(made_name) == name)
        {
            extra.push(entry.path());
        }
    }

    extra.sort();
    Ok(extra)
}

fn files() -> Result<Vec<(String, Vec<u8>)>, Failure> {
    let shells = [
        (Shell::Bash, format!("{BIN}.bash")),
        (Shell::Fish, format!("{BIN}.fish")),
        (Shell::Zsh, format!("_{BIN}")),
    ];

    let mut made: Vec<(String, Vec<u8>)> = shells
        .into_iter()
        .map(|(shell, name)| {
            let mut text = Vec::new();
            toolbox_cli::complete::registration(shell, &mut text)
                .with_context(|| format!("cannot make {name}"))?;
            Ok((name, text))
        })
        .collect::<Result<_, Failure>>()?;

    // The exit codes belong in the man page, the help leaves them out.
    let top = Cli::command().after_long_help(format!(
        "{}\n\n{}",
        toolbox_cli::args::EXAMPLES,
        toolbox_cli::Exit::table()
    ));

    made.extend(man::pages(top));
    Ok(made)
}

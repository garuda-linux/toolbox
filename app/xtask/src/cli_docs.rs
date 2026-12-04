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

use clap::CommandFactory as _;
use clap_complete::Shell;
use toolbox_cli::args::Cli;

use crate::{Failure, Mode, root, write_file};

const DIR: &str = "data/cli";
const BIN: &str = "garuda-toolbox";

pub fn cli_docs(mode: Mode) -> Result<String, Failure> {
    if mode == Mode::Check {
        let guide = fs::read_to_string(root().join(exits::GUIDE))
            .map_err(|error| Failure::Problems(vec![format!("{}: {error}", exits::GUIDE)]))?;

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

    if mode == Mode::Check {
        let mut stale: Vec<String> = extra
            .iter()
            .map(|path| {
                format!(
                    "{} is made by no command any more, run `cargo xtask cli-docs`",
                    path.display()
                )
            })
            .collect();

        stale.extend(
            generated
                .iter()
                .filter(|(name, text)| {
                    fs::read(dir.join(name)).ok().as_deref() != Some(text.as_slice())
                })
                .map(|(name, _)| {
                    format!(
                        "{}/{name} is out of date, run `cargo xtask cli-docs`",
                        dir.display()
                    )
                }),
        );

        return if stale.is_empty() {
            Ok(format!(
                "{} command line files are up to date",
                generated.len()
            ))
        } else {
            Err(Failure::Problems(stale))
        };
    }

    if mode == Mode::DryRun {
        return Ok(format!(
            "would write {} command line files",
            generated.len()
        ));
    }

    fs::create_dir_all(dir).map_err(|error| Failure::Problems(vec![error.to_string()]))?;
    for (name, text) in &generated {
        write_file(&dir.join(name), text).map_err(|error| {
            Failure::Problems(vec![format!("{}/{name}: {error}", dir.display())])
        })?;
    }

    for path in &extra {
        fs::remove_file(path)
            .map_err(|error| Failure::Problems(vec![format!("{}: {error}", path.display())]))?;
    }

    Ok(format!(
        "wrote {} command line files to {}",
        generated.len(),
        dir.display()
    ))
}

/// Without this, a file of a removed command would stay in the folder unseen.
fn extra_files(dir: &Path, made: &[(String, Vec<u8>)]) -> Result<Vec<PathBuf>, Failure> {
    let problem = |error: io::Error| Failure::Problems(vec![format!("{}: {error}", dir.display())]);
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(problem(error)),
    };

    let mut extra = Vec::new();
    for entry in entries {
        let entry = entry.map_err(problem)?;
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
                .map_err(|error| Failure::Problems(vec![format!("{name}: {error}")]))?;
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

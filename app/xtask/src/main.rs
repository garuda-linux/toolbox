//! `cargo xtask <task>`: repository tasks for development and CI. Not
//! installed. Paths are relative to the repository root unless given.

mod apps;
mod catalog_ftl;
mod catalog_readable;
mod catalogs;
mod cli_docs;
mod guide_links;
mod icons;
mod manifests;
#[cfg(test)]
mod tests;
mod text_ids;
mod translations;

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context as _;
use clap::Parser as _;
use regex::Regex;

/// The catalogs besides the toggle catalogs: skel, config files and colour
/// schemes.
const FIXED_CATALOGS: usize = 3;
/// The app's locale folders, relative to the repository root.
const LOCALES_DIR: &str = "crates/services/i18n";
const ENGLISH: &str = "en-US";

/// Repository tasks for development and CI.
#[derive(Debug, clap::Parser)]
#[command(name = "cargo xtask", bin_name = "cargo xtask")]
enum Task {
    /// Writes every locale's catalog.ftl from the catalogs
    CatalogFtl(Check),
    /// Writes the helper's table of the read-only configuration files
    CatalogReadable(Check),
    /// Loads every catalog and reports each broken one
    CatalogValidate {
        /// The catalog folder, data/catalog by default
        dir: Option<PathBuf>,
    },
    /// Writes the shell completion hooks and the man pages
    CliDocs(Check),
    /// Checks that every link of the guide finds its page and heading
    GuideLinks,
    /// Writes the source JSON for Transifex
    I18nExport {
        /// Also each locale's current translations, to seed Transifex
        #[arg(long)]
        translations: bool,
        #[command(flatten)]
        check: Check,
    },
    /// Writes the translations from Transifex into the Fluent files
    I18nImport(ImportArgs),
    /// Checks that every icon name of the catalogs exists in Breeze
    IconsCheck {
        /// The Breeze folder, the first in `XDG_DATA_DIRS` by default
        theme: Option<PathBuf>,
    },
    /// Checks where the dependencies of every Cargo.toml come from
    ManifestsCheck,
    /// Checks that every text id written out in the code has an English text
    TextIds,
    /// Writes the Discover catalogs from the Arch wiki's lists
    WikiSync(apps::tasks::WikiArgs),
}

#[derive(Debug, clap::Args)]
struct Check {
    /// Fails when a file differs from what the task would write, writes nothing
    #[arg(long)]
    check: bool,
}

#[derive(Debug, clap::Args)]
struct ImportArgs {
    /// Fails when a Fluent file is behind its translations, writes nothing
    #[arg(long, conflicts_with = "dry_run")]
    check: bool,
    /// Lists the files it would change, writes nothing
    #[arg(long)]
    dry_run: bool,
}

/// What a task that writes files does with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Write,
    /// Fails when a file differs from what it would write.
    Check,
}

/// What `i18n-import` does with the Fluent files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImportMode {
    Write,
    /// Reports what it would write.
    DryRun,
    /// Fails when a file differs from what it would write.
    Check,
}

impl Check {
    const fn mode(&self) -> Mode {
        if self.check { Mode::Check } else { Mode::Write }
    }
}

impl ImportArgs {
    const fn mode(&self) -> ImportMode {
        match (self.check, self.dry_run) {
            (true, _) => ImportMode::Check,
            (false, true) => ImportMode::DryRun,
            (false, false) => ImportMode::Write,
        }
    }
}

#[derive(Debug)]
enum Failure {
    /// The task ran and found problems, one line each.
    Problems(Vec<String>),
    /// The task could not run to its end.
    Error(anyhow::Error),
}

impl From<anyhow::Error> for Failure {
    fn from(error: anyhow::Error) -> Self {
        Self::Error(error)
    }
}

impl Task {
    fn run(self) -> Result<String, Failure> {
        match self {
            Self::CatalogFtl(check) => catalog_ftl::catalog_ftl(check.mode()),
            Self::CatalogReadable(check) => catalog_readable::catalog_readable(check.mode()),
            Self::CatalogValidate { dir } => catalog_validate(dir),
            Self::CliDocs(check) => cli_docs::cli_docs(check.mode()),
            Self::GuideLinks => guide_links::guide_links(),
            Self::I18nExport {
                translations,
                check,
            } => translations::i18n_export(translations, check.mode()),
            Self::I18nImport(import) => translations::i18n_import(import.mode()),
            Self::IconsCheck { theme } => icons::icons_check(theme),
            Self::ManifestsCheck => manifests::manifests_check(),
            Self::TextIds => text_ids::text_ids(),
            Self::WikiSync(args) => apps::tasks::wiki_sync(args),
        }
    }
}

fn main() -> ExitCode {
    // A closed stdout or stderr leaves nowhere to report to.
    match Task::parse().run() {
        Ok(message) => {
            writeln!(io::stdout(), "{message}").ok();

            ExitCode::SUCCESS
        }
        Err(Failure::Problems(lines)) => {
            let mut err = io::stderr().lock();

            for line in lines {
                writeln!(err, "{line}").ok();
            }

            ExitCode::FAILURE
        }
        Err(Failure::Error(error)) => {
            writeln!(io::stderr(), "{error:#}").ok();

            ExitCode::FAILURE
        }
    }
}

/// The repository root: xtask always runs from the source tree.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The text of a file that may not exist yet. Any other failure, such as
/// bytes that are not UTF-8, stops the task, so a write never replaces a
/// file that could not be read.
pub(crate) fn read_optional(path: &Path) -> anyhow::Result<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

/// Writes `bytes` to `path`, making its folder first. The bytes go to a
/// file beside it that is then renamed over it, so a failed write never
/// leaves a cut file for the next check to read.
pub(crate) fn write_file(path: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    let folder = path.parent().unwrap_or_else(|| Path::new(""));
    std::fs::create_dir_all(folder)?;

    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temporary = folder.join(format!(".{name}.{}.tmp", std::process::id()));
    let written =
        std::fs::write(&temporary, bytes).and_then(|()| std::fs::rename(&temporary, path));

    if written.is_err() {
        // The write's own error is the one to report.
        std::fs::remove_file(&temporary).ok();
    }

    written
}

/// Writes `text` to `path` when the file differs, or with [`Mode::Check`]
/// gives the line that names `task` as the one to run.
fn write_or_stale(
    path: &Path,
    text: impl AsRef<[u8]>,
    mode: Mode,
    task: &str,
) -> anyhow::Result<Option<String>> {
    if read_optional(path)?.as_bytes() == text.as_ref() {
        return Ok(None);
    }

    let shown = path.display();
    match mode {
        Mode::Check => Ok(Some(format!(
            "{shown} is out of date: run `cargo xtask {task}`"
        ))),
        Mode::Write => {
            write_file(path, text).with_context(|| format!("cannot write {shown}"))?;
            Ok(None)
        }
    }
}

/// A pattern that fails to compile is a mistake in xtask. Skipping it would
/// turn the check that uses it into a silent pass.
#[expect(
    clippy::expect_used,
    reason = "patterns are constants exercised by the tests"
)]
fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

/// Loads every catalog in `dir` (default `data/catalog`) and reports each
/// broken one.
fn catalog_validate(dir: Option<PathBuf>) -> Result<String, Failure> {
    let (dir, shown) = dir.map_or_else(
        || {
            (
                root().join(catalogs::SOURCE_DIR),
                catalogs::SOURCE_DIR.to_owned(),
            )
        },
        |dir| {
            let shown = dir.display().to_string();
            (dir, shown)
        },
    );

    let loaded = catalogs::load(&dir)
        .map_err(|errors| Failure::Problems(errors.iter().map(ToString::to_string).collect()))?;

    let unused = catalogs::unused_writable(&dir, &loaded.config_files);

    if !unused.is_empty() {
        return Err(Failure::Problems(
            unused.iter().map(ToString::to_string).collect(),
        ));
    }

    let files = FIXED_CATALOGS + loaded.toggles.len();

    Ok(format!("{files} catalogs in {shown} are valid"))
}

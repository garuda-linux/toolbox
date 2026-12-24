use core::fmt::Write as _;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use toolbox_catalog::{Check, ToggleCatalog};
use toolbox_plan::PackageName;
use toolbox_system::{Libalpm, SyncSource};

use super::{CATEGORIES, Category, Lists, TARGET_DIR, moves, wiki};
use crate::{Failure, root};

/// Where `wiki-sync` saves the fetched pages by default, beside the build
/// output so they are never committed.
const SOURCES_DIR: &str = "target/wiki-sources";

/// Whether the run writes, and whether it may move an app to another first
/// package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writing {
    DryRun,
    Write,
    WriteAcceptingMoves,
}

#[derive(Debug, Default, PartialEq, Eq, clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a flag of its own on the command line"
)]
pub struct WikiArgs {
    /// Reads the saved pages in this folder instead of fetching them
    #[arg(long)]
    pub local: Option<PathBuf>,
    /// Where the fetched pages are saved
    #[arg(long)]
    pub sources: Option<PathBuf>,
    /// Where the catalogs go, data/catalog/apps by default
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// Keeps the apps only the AUR offers
    #[arg(long)]
    pub include_aur: bool,
    /// Keeps every repository app when the sync databases cannot be read
    #[arg(long)]
    pub unfiltered: bool,
    /// Writes the catalogs, else the run only reports
    #[arg(long)]
    pub write: bool,
    /// Lets the write move an app to another first package
    #[arg(long, requires = "write")]
    pub accept_moves: bool,
}

impl WikiArgs {
    pub const fn writing(&self) -> Writing {
        match (self.write, self.accept_moves) {
            (true, true) => Writing::WriteAcceptingMoves,
            (true, false) => Writing::Write,
            (false, _) => Writing::DryRun,
        }
    }
}

pub fn wiki_sync(args: WikiArgs) -> Result<String, Failure> {
    let mut report = String::new();

    let offered = offered_packages(&Libalpm::system(), &mut report, args.unfiltered)?;

    let mut found = Vec::with_capacity(CATEGORIES.len());
    let mut problems = Vec::new();

    for category in CATEGORIES {
        match page_text(category, &args) {
            Ok(text) => {
                let (apps, not_offered) =
                    wiki::keep(wiki::parse_page(&text), offered.as_ref(), args.include_aur);

                // Writing to a String cannot fail.
                writeln!(
                    report,
                    "{}: {} apps found, {not_offered} not offered",
                    category.id,
                    apps.len(),
                )
                .ok();
                found.push((category, apps));
            }
            Err(error) => problems.push(format!("{error:#}")),
        }
    }

    if !problems.is_empty() {
        return Err(Failure::Problems(problems));
    }

    let lists = Lists::new(found).without_protected_commands();
    let writing = args.writing();
    let out = args.out.unwrap_or_else(|| root().join(TARGET_DIR));

    let catalogs = shipped(&root().join(TARGET_DIR))?;

    for line in package_diff(&shipped_packages(&catalogs), &lists.packages()) {
        writeln!(report, "{line}").ok();
    }

    let moved = moves::moves(&moves::firsts(&catalogs), &lists);

    moves::gate(&moved, writing).map_err(Failure::Problems)?;

    for line in &moved {
        writeln!(report, "{line}").ok();
    }

    let summary = finish(&lists, &out, writing != Writing::DryRun)?;

    report.push_str(&summary);

    for line in lists.dropped() {
        write!(report, "\nleft out {line}").ok();
    }

    Ok(report)
}

/// Writes the catalogs into `out` when `write` is set. A wiki page that
/// broke would empty its catalog, so without it the run only reports.
///
/// # Errors
///
/// When a catalog cannot be written.
pub fn finish(lists: &Lists, out: &Path, write: bool) -> anyhow::Result<String> {
    if write {
        return lists.write(out);
    }

    Ok(format!(
        "dry run: nothing written to {}. Check the lines above, then pass --write.",
        out.display()
    ))
}

/// The packages of the sync databases. Without them the sync fails,
/// unless `--unfiltered` keeps every repository app with a warning.
pub fn offered_packages(
    source: &dyn SyncSource,
    report: &mut String,
    unfiltered: bool,
) -> anyhow::Result<Option<BTreeSet<PackageName>>> {
    match source.offered() {
        Ok(offered) => Ok(Some(offered.0)),
        Err(error) if unfiltered => {
            writeln!(
                report,
                "warning: no sync databases ({error}), every repository app is kept"
            )
            .ok();
            Ok(None)
        }
        Err(error) => {
            Err(error).context("no sync databases, pass --unfiltered to keep every repository app")
        }
    }
}

pub fn package_diff(before: &BTreeSet<String>, after: &BTreeSet<String>) -> Vec<String> {
    let mut lines = Vec::new();

    for name in after.difference(before) {
        lines.push(format!("package added: {name}"));
    }

    for name in before.difference(after) {
        lines.push(format!("package removed: {name}"));
    }

    lines
}

/// Every package the shipped catalogs check or install beside it.
pub fn shipped_packages(catalogs: &[(Category, ToggleCatalog)]) -> BTreeSet<String> {
    let mut packages = BTreeSet::new();

    for (_, catalog) in catalogs {
        for section in catalog.sections() {
            for entry in section.entries() {
                if let Check::Package(name) = entry.check() {
                    packages.insert(name.as_str().to_owned());
                }

                for name in entry.also() {
                    packages.insert(name.as_str().to_owned());
                }
            }
        }
    }

    packages
}

/// The shipped catalog of each category that has one. A missing file is
/// left out, a new category has none yet.
///
/// # Errors
///
/// When an existing catalog cannot be read or parsed: counted as empty it
/// would show every package of its category as added.
pub fn shipped(dir: &Path) -> anyhow::Result<Vec<(Category, ToggleCatalog)>> {
    let mut catalogs = Vec::new();

    for category in CATEGORIES {
        let path = dir.join(category.file_name());

        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        };

        let catalog = ToggleCatalog::parse(&text, &category.file_name())
            .with_context(|| format!("cannot parse {}", path.display()))?;

        catalogs.push((category, catalog));
    }

    Ok(catalogs)
}

fn page_text(category: Category, args: &WikiArgs) -> anyhow::Result<String> {
    if let Some(dir) = &args.local {
        return wiki::read_source(category, dir);
    }

    let sources = args
        .sources
        .clone()
        .unwrap_or_else(|| root().join(SOURCES_DIR));

    fs::create_dir_all(&sources).with_context(|| format!("cannot create {}", sources.display()))?;

    wiki::fetch(category, &sources)
}

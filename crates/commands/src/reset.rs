//! `maintenance reset`: programs' settings put back from /etc/skel, as
//! the Maintenance page's settings reset does. The replaced files stay
//! as backups beside them.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::path::Path;

use serde::Serialize;
use tokio::runtime::{Handle, Runtime};
use toolbox_catalog::{SKEL_ROOT, SkelCatalog, SkelEntry};
use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, ReadList, ResetArgs, ResetList};
use toolbox_cli::confirm::Prompt;
use toolbox_cli::output::{Mark, Row};
use toolbox_config::Paths;
use toolbox_plan::EntryId;
use toolbox_system::skel::shelf::{
    Copying, Outcome, Pending, SkelRow, offered, pending, replaces_any, reset,
};

use crate::act::run;
use crate::change::Refused;
use crate::out::{Listing, Out, unavailable};
use crate::terminal::Terminal;
use crate::{catalogs, filter};

/// Where the settings come from and where they go.
struct Folders<'a> {
    pub skel_root: &'a Path,
    pub home: &'a Path,
}

#[derive(Clone, Serialize)]
struct ResetRow {
    id: String,
    name: String,
    /// The files in the home folder a reset replaces.
    replaces: Vec<String>,
}

impl filter::Named for ResetRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.id.as_str(), self.name.as_str()].into_iter()
    }
}

pub fn command(args: &ResetArgs, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let Some(catalog) = catalogs().skel else {
        return unavailable("the settings that can be reset could not be read", out);
    };

    let paths = Paths::from_process();
    let folders = Folders {
        skel_root: Path::new(SKEL_ROOT),
        home: paths.home(),
    };

    match &args.list {
        Some(ResetList::List(read)) => list(read, &catalog, folders.skel_root, out),
        None => {
            let mut terminal = Terminal {
                color: out.settings().color,
            };

            let chosen = chosen(&args.entries, &catalog, folders.skel_root);
            match chosen {
                Ok(entries) => carry_out(
                    &entries,
                    args.confirm,
                    &folders,
                    &mut terminal,
                    runtime.handle(),
                    out,
                ),
                Err(refused) => run(Err(refused), args.confirm, None, runtime, out),
            }
        }
    }
}

fn rows(catalog: &SkelCatalog, skel_root: &Path) -> Vec<ResetRow> {
    offered(catalog, skel_root)
        .into_iter()
        .map(|row: SkelRow| ResetRow {
            id: row.entry.to_string(),
            name: row.name,
            replaces: row.targets,
        })
        .collect()
}

/// The ids `maintenance reset` takes, for completion.
pub fn ids(catalog: &SkelCatalog, skel_root: &Path) -> Vec<String> {
    rows(catalog, skel_root)
        .into_iter()
        .map(|row| row.id)
        .collect()
}

fn list(read: &ReadList, catalog: &SkelCatalog, skel_root: &Path, out: &mut Out<'_>) -> Exit {
    filter::print_all(read, &rows(catalog, skel_root), out, |rows| Listing {
        title: "Settings to reset",
        summary: Some(rows.len().to_string()),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                Row::new(
                    Mark::On,
                    [
                        Cow::from(row.id.as_str()),
                        Cow::from(row.replaces.join(", ")),
                    ],
                )
            })
            .collect(),
        hint: Some(Cow::Borrowed("garuda-toolbox maintenance reset <id>...")),
    })
}

/// The entries `ids` name, each once, in the order given.
///
/// # Errors
///
/// [`Refused::Unknown`] for an id the list lacks.
fn chosen(
    ids: &[EntryId],
    catalog: &SkelCatalog,
    skel_root: &Path,
) -> Result<Vec<SkelEntry>, Refused> {
    let rows = rows(catalog, skel_root);
    let mut entries: Vec<SkelEntry> = Vec::new();

    for id in ids {
        let offered = rows.iter().any(|row| row.id == id.as_str());
        let Some(entry) = catalog.entry(id).filter(|_entry| offered) else {
            let text = format!("no settings are called `{id}`, see `maintenance reset list`");
            return Err(
                Refused::Unknown(text).hinted(id.as_str(), rows.iter().map(|row| row.id.as_str()))
            );
        };

        if !entries.iter().any(|known| known.id() == entry.id()) {
            entries.push(entry.clone());
        }
    }

    Ok(entries)
}

#[expect(
    clippy::too_many_arguments,
    reason = "the ports and the terminal, each a seam the tests use"
)]
fn carry_out(
    entries: &[SkelEntry],
    confirm: Confirm,
    folders: &Folders<'_>,
    prompt: &mut dyn Prompt,
    runtime: &Handle,
    out: &mut Out<'_>,
) -> Exit {
    let pending: Vec<Vec<Pending>> = entries
        .iter()
        .map(|entry| pending(entry, folders.skel_root, folders.home))
        .filter(|files| !files.is_empty())
        .collect();

    if pending.is_empty() {
        if confirm.json {
            write!(out, "{}", crate::apply::nothing_lines());
        } else {
            writeln!(out, "Nothing to do: the settings are the defaults already.");
        }

        return Exit::Success;
    }

    if confirm.json {
        let commands: Vec<Vec<String>> = pending
            .iter()
            .map(|files| {
                files
                    .iter()
                    .map(|copy| {
                        let file = copy.file.display();
                        format!("copy {}/{file} to ~/{file}", folders.skel_root.display())
                    })
                    .collect()
            })
            .collect();

        write!(out, "{}", crate::apply::plan_line(&commands));
    } else {
        let paint = out.paint();
        writeln!(out, "{}", paint.title("Reset settings", None));
        for file in pending.iter().flatten() {
            let new = match file.copying {
                Copying::New => "  (new)",
                Copying::Replacing => "",
            };

            writeln!(
                out,
                "{}",
                paint.item(&format!("~/{}{new}", file.file.display()))
            );
        }

        if replaces_any(pending.iter().flatten()) {
            let hint = paint.hint("Each replaced file is kept as a backup beside it.");
            writeln!(out, "{hint}");
        }
    }

    if confirm.dry_run {
        return Exit::Success;
    }

    if !confirm.json {
        crate::apply::set_apart(prompt, confirm.asking(), out);
    }

    if let Some(refused) = crate::interrupt::asked(prompt, confirm.asking(), None, runtime, out) {
        return refused;
    }

    let outcome = reset(entries, folders.skel_root, folders.home);
    report(&outcome, confirm.json, out)
}

fn report(outcome: &Outcome, as_json: bool, out: &mut Out<'_>) -> Exit {
    let exit = if outcome.failed.is_empty() {
        Exit::Success
    } else {
        Exit::Failure
    };

    let failed = format!("could not reset: {}", outcome.failed.join(", "));
    if as_json {
        if exit != Exit::Success {
            write!(out, "{}", crate::apply::error_line(&failed, None));
        }

        write!(out, "{}", crate::apply::done_line(exit == Exit::Success));
        return exit;
    }

    let paint = out.paint();
    if outcome.failed.is_empty() {
        writeln!(out, "{}", paint.item(&reset_count(outcome)));
    } else {
        crate::out::say_error(out, &failed);
    }

    exit
}

/// `Reset 2 files (1 new).`, the new part only when a file was new.
fn reset_count(outcome: &Outcome) -> String {
    let files = if outcome.copied == 1 { "file" } else { "files" };
    let new = match outcome.created {
        0 => String::new(),
        created => format!(" ({created} new)"),
    };

    format!("Reset {} {files}{new}.", outcome.copied)
}

//! The Config Files page's commands.
//!
//! Every edit works on a private copy in the user's editor, right in this
//! terminal. The changes are shown, and a yes writes them: a root-owned
//! file through garuda-toolbox-helper, a file of the user as the user.

mod copy;
mod editor;
#[cfg(test)]
mod tests;
mod unread;

use core::sync::atomic::AtomicBool;
use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use tokio::runtime::Runtime;
use toolbox_catalog::{ConfigFileCatalog, ConfigSection};
use toolbox_cli::Exit;
use toolbox_cli::args::{ConfigEdit, ConfigsCommand};
use toolbox_cli::confirm::Prompt;
use toolbox_cli::output::Row;
use toolbox_core::features::configs::session::EditedFile;
use toolbox_core::features::configs::{ConfigKey, Diff, rows, target, view_target, write_plan};
use toolbox_plan::{ConfigEntryLocation, ConfigText, Editor, WritableConfigPath};
use toolbox_services::catalogs::catalog_dir_from_env;
use toolbox_services::configs::specs;
use toolbox_state::configs::Listing;
use toolbox_system::{ConfigFileSource, EditFolder, SystemConfigFiles};
use toolbox_text::OutsideText;

use self::copy::Removed;
pub use self::unread::{Unread, read_problem};
use self::unread::{read_home, root_problem, writable_home};
use super::act::run;
use super::change::Refused;
use super::out::Listing as Shown;
use super::terminal::Terminal;
use super::unavailable;
use crate::out::Out;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileRow {
    #[serde(rename = "id")]
    pub key: String,
    pub path: String,
    pub name: String,
    pub admin: bool,
    pub read_only: bool,
}

pub fn command(command: ConfigsCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let catalog = match ConfigFileCatalog::load(&catalog_dir_from_env()) {
        Ok(catalog) => catalog,
        Err(error) => {
            let what = format!("the config files catalog could not be read: {error}");
            return unavailable(&what, out);
        }
    };

    let source = SystemConfigFiles::system(Arc::new(super::root::helper(out.settings())));
    let listing = source.listing(&specs(&catalog));

    match command {
        ConfigsCommand::List(read) => {
            super::filter::print_all(&read, &files(&catalog, &listing), out, file_listing)
        }
        ConfigsCommand::Show(args) => show(&args.key, &catalog, &listing, &source, out),
        ConfigsCommand::Edit(args) => {
            let terminal = Terminal {
                color: out.settings().color,
            };

            edit(&args, &catalog, &listing, &source, &terminal, runtime, out)
        }
    }
}

pub fn files(catalog: &ConfigFileCatalog, listing: &Listing) -> Vec<FileRow> {
    let expanded = catalog
        .sections()
        .iter()
        .flat_map(ConfigSection::entries)
        .map(|entry| entry.id().clone())
        .collect();

    rows(catalog, listing, &expanded, "")
        .into_iter()
        .filter_map(toolbox_core::features::configs::Row::into_entry)
        .filter(|entry| !entry.is_folder())
        .map(|entry| FileRow {
            key: entry.key.to_string(),
            path: entry.path,
            name: entry.name,
            admin: entry.admin,
            read_only: entry.read_only,
        })
        .collect()
}

/// The write-back plan of an edit that changed something, `None` when
/// the copy is as the file was.
pub fn write_back(
    file: &EditedFile,
    original: &ConfigText,
    edited: ConfigText,
) -> Option<toolbox_plan::Plan> {
    (original != &edited).then(|| write_plan(file.write(edited, original.fingerprint())))
}

/// The files as a list with a header, since a key and a path look alike.
fn file_listing<'a>(rows: &[&'a FileRow]) -> Shown<'a> {
    let note = |row: &FileRow| match (row.read_only, row.admin) {
        (true, _) => "read only",
        (false, true) => "root",
        (false, false) => "",
    };

    let read_only = rows.iter().filter(|row| row.read_only).count();
    let needs_root = |row: &&&FileRow| row.admin && !row.read_only;
    let root = rows.iter().filter(needs_root).count();
    let mut summary = vec![rows.len().to_string()];
    match root {
        0 => {}
        1 => summary.push("1 needs root".to_owned()),
        _ => summary.push(format!("{root} need root")),
    }

    if read_only > 0 {
        summary.push(format!("{read_only} read only"));
    }

    Shown {
        title: "Config files",
        summary: Some(summary.join(", ")),
        head: &["KEY", "PATH", "NOTE"],
        rows: rows
            .iter()
            .map(|row| Row::plain([row.key.as_str(), row.path.as_str(), note(row)]))
            .collect(),
        hint: Some(Cow::Borrowed("garuda-toolbox configs edit <key>")),
    }
}

fn show(
    key: &str,
    catalog: &ConfigFileCatalog,
    listing: &Listing,
    source: &dyn ConfigFileSource,
    out: &mut Out<'_>,
) -> Exit {
    let found = key.parse::<ConfigKey>().ok().and_then(|key| {
        view_target(catalog, listing, &key)
            .map(ConfigEntryLocation::Root)
            .or_else(|| target(catalog, listing, &key))
    });

    let text = match found {
        Some(ConfigEntryLocation::Root(path)) => source
            .read(&path, &Arc::new(AtomicBool::new(false)))
            .map(|read| read.content.as_str().to_owned())
            .map_err(|problem| root_problem(&problem, &path)),
        Some(ConfigEntryLocation::Home(path)) => source
            .home_file(&path)
            .ok_or_else(|| Unread::new("the file was not read: there is no home folder", None))
            .and_then(|file| read_home(&file)),
        None => return unknown(key, out),
    };

    match text {
        Ok(text) => {
            write!(out, "{}", OutsideText::keep_lines(&text));
            Exit::Success
        }
        Err(unread) => {
            unread.say(out);
            unread.exit
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "one command's parts, used once")]
fn edit(
    args: &ConfigEdit,
    catalog: &ConfigFileCatalog,
    listing: &Listing,
    source: &dyn ConfigFileSource,
    terminal: &dyn Prompt,
    runtime: &Runtime,
    out: &mut Out<'_>,
) -> Exit {
    let Ok(key) = args.key.parse::<ConfigKey>() else {
        return unknown(&args.key, out);
    };

    if view_target(catalog, listing, &key).is_some() {
        crate::say_error(out, "this file is shown, never edited here");
        return Exit::PageRule;
    }

    let Some(found) = target(catalog, listing, &key) else {
        return unknown(&args.key, out);
    };

    if args.confirm.json {
        // The editor takes the terminal, which JSON Lines leave to nobody.
        crate::say_error(out, "the editor needs the terminal, leave out --json");
        return Exit::NeedsYes;
    }

    if !terminal.is_terminal() {
        crate::say_error(out, "the editor needs a terminal\nrun it in a terminal");
        return Exit::NeedsYes;
    }

    let Some(editor) = editor::editor(source, out.settings()) else {
        let text = "no editor found: set EDITOR to micro, nano, vim or another known one";
        crate::say_error(out, text);
        return Exit::Unavailable;
    };

    let (file, content) = match read_for_edit(found, source) {
        Ok(read) => read,
        Err(unread) => {
            unread.say(out);
            return unread.exit;
        }
    };

    let copies = EditFolder::from_env(
        |name| std::env::var_os(name),
        toolbox_config::Paths::from_process().cache_dir().as_deref(),
    );

    let mut copy = match copies.create(file.file_name(), &content) {
        Ok(copy) => Removed::new(&copies, copy),
        Err(error) => {
            crate::say_error(out, &format!("no private copy could be made: {error}"));
            return Exit::Failure;
        }
    };

    review(editor, &mut copy, &file, &content, args, runtime, out)
}

/// The text of `found` and the file the write goes to: for a root-owned
/// file the real path its links lead to.
fn read_for_edit(
    found: ConfigEntryLocation,
    source: &dyn ConfigFileSource,
) -> Result<(EditedFile, ConfigText), Unread> {
    match found {
        ConfigEntryLocation::Root(path) => {
            let read = source
                .read(&path, &Arc::new(AtomicBool::new(false)))
                .map_err(|problem| root_problem(&problem, &path))?;

            let target = WritableConfigPath::try_from(read.path)
                .map_err(|refused| Unread::new(refused.to_string(), None).exit(Exit::PageRule))?;

            Ok((EditedFile::Root(target), read.content))
        }
        ConfigEntryLocation::Home(path) => {
            let file = source
                .home_file(&path)
                .ok_or_else(|| Unread::new("there is no home folder", None))?;

            let text = read_home(&file)?;
            writable_home(&file)?;

            let content = ConfigText::new(text).map_err(|error| {
                Unread::new("the file is no usable text", Some(error.to_string()))
            })?;

            Ok((EditedFile::Home(path), content))
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "one edit's parts, used once")]
fn review(
    editor: Editor,
    copy: &mut Removed<'_>,
    file: &EditedFile,
    original: &ConfigText,
    args: &ConfigEdit,
    runtime: &Runtime,
    out: &mut Out<'_>,
) -> Exit {
    crate::interrupt::listen(runtime.handle());
    let opened = Instant::now();
    let ended = edit_in_place(editor, Path::new(copy.copy().as_str()), out);
    out.left_out(opened.elapsed());
    let ended = crate::interrupt::heard().map_or(ended, crate::interrupt::Signal::exit);
    if ended != Exit::Success {
        return ended;
    }

    let edited = match copy.copies().read(copy.copy()) {
        Ok(Ok(text)) => text,
        Ok(Err(invalid)) => {
            crate::say_error(
                out,
                &format!("the edited copy is no usable text: {invalid}"),
            );

            say_kept(copy, out);
            return Exit::Failure;
        }
        Err(error) => {
            crate::say_error(out, &format!("the edited copy was not read: {error}"));
            if copy.may_exist() {
                say_kept(copy, out);
            }

            return Exit::Failure;
        }
    };

    let shown = Diff::new(original.as_str(), edited.as_str()).plain();
    let Some(plan) = write_back(file, original, edited) else {
        writeln!(out, "Nothing to do: the file is unchanged.");
        return Exit::Success;
    };

    write!(out, "{shown}");
    let exit = run(Ok(plan), args.confirm, None, runtime, out);

    keep_unsaved(exit, copy, out);
    exit
}

/// A file that changed on disk meanwhile, or any other failed write, must
/// not lose the edit, nor must a refused password. A no or a stop gave it up.
fn keep_unsaved(exit: Exit, copy: &mut Removed<'_>, out: &mut Out<'_>) {
    if matches!(exit, Exit::Failure | Exit::Refused) {
        say_kept(copy, out);
    }
}

fn say_kept(copy: &mut Removed<'_>, out: &mut Out<'_>) {
    let stays = copy.keep();
    let kept = format!("the edit is kept in {} {stays}", copy.copy().as_str());

    let hint = out.paint().hint(&kept);
    out.say_errors(&format!("{hint}\n"));
}

/// The editor on `file`, in this terminal, as the user. The path is
/// absolute, so no editor reads it as an option.
fn edit_in_place(editor: Editor, file: &Path, out: &mut Out<'_>) -> Exit {
    let program = toolbox_system::locate_editor(editor.program())
        .unwrap_or_else(|| editor.program().path().into());

    let mut command = std::process::Command::new(program);
    if editor == Editor::Emacs {
        command.arg("-nw");
    }

    let status = command.arg(file).status();

    match status {
        Ok(status) if status.success() => Exit::Success,
        Ok(status) => {
            let text = format!("the editor ended with {status}, nothing is saved");
            crate::say_error(out, &text);
            Exit::Failure
        }
        Err(error) => {
            crate::say_error(out, &format!("the editor did not start: {error}"));
            Exit::Failure
        }
    }
}

fn unknown(key: &str, out: &mut Out<'_>) -> Exit {
    let known = super::names::config_keys();

    Refused::Unknown(format!(
        "no config file is called `{key}`, see `configs list`"
    ))
    .hinted(key, known.iter().map(String::as_str))
    .say(out)
}

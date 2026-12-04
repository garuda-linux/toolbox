//! The Config Files page: the rows, what a row opens and which editor runs.
//!
//! An edit works on a private copy in the Console editor and the review
//! shows the changes before the write. A root-owned file is written by
//! garuda-toolbox-helper and never opened as root. A read-only entry shows
//! its text only.

pub mod diff;
mod key;
pub mod session;
#[cfg(test)]
mod tests;
pub mod viewing;

use std::collections::BTreeSet;

pub use diff::{Change, Diff, Line};
pub use key::{ConfigKey, ConfigKeyError};
use toolbox_catalog::{ConfigEntry, ConfigFileCatalog, SectionId};
use toolbox_plan::{
    ConfigEntryLocation, ConfigFileName, ConfigFilePath, EditCopy, Editor, EntryId, FetchRefusal,
    HomePath, Plan, RootAction, UserAction,
};
use toolbox_state::configs::{Found, Link, Listing};

use self::session::EditWrite;
use super::search::{Needle, Searchable};

/// Why a click on a row did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum Refusal {
    /// The row is no file, or it is gone.
    Unknown,
    /// Another edit or read runs.
    Busy,
    /// The catalog only shows the file.
    ReadOnly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Home(HomePath),
    Root(ConfigFilePath),
}

/// What a row's button does. A row without one has no button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Shows the text read only.
    View,
    /// Opens the text in the Console editor.
    Edit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Section {
        id: SectionId,
        /// English from the catalog.
        title: String,
        icon: String,
    },
    Entry(EntryRow),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryRow {
    /// What the page's commands take.
    pub key: ConfigKey,
    pub kind: EntryKind,
    /// English from the catalog, except for a child: its file name.
    pub name: String,
    pub path: String,
    pub description: Option<String>,
    pub url: Option<String>,
    /// The file belongs to root: saving an edit needs an administrator.
    pub admin: bool,
    /// Shown but never edited here: the file hands out root or the
    /// accounts, so the helper does not write it.
    pub read_only: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryKind {
    File {
        action: Option<Action>,
        link: Option<Link>,
    },
    Folder {
        expanded: bool,
        count: usize,
    },
    /// A file of an opened folder.
    Child {
        action: Option<Action>,
    },
}

impl Row {
    pub fn into_entry(self) -> Option<EntryRow> {
        match self {
            Self::Entry(entry) => Some(entry),
            Self::Section {
                id: _,
                title: _,
                icon: _,
            } => None,
        }
    }
}

impl EntryRow {
    pub const fn is_folder(&self) -> bool {
        matches!(
            self.kind,
            EntryKind::Folder {
                expanded: _,
                count: _,
            }
        )
    }

    pub const fn action(&self) -> Option<Action> {
        match self.kind {
            EntryKind::File { action, link: _ } | EntryKind::Child { action } => action,
            EntryKind::Folder {
                expanded: _,
                count: _,
            } => None,
        }
    }

    pub const fn link(&self) -> Option<&Link> {
        match &self.kind {
            EntryKind::File { action: _, link } => link.as_ref(),
            EntryKind::Folder {
                expanded: _,
                count: _,
            }
            | EntryKind::Child { action: _ } => None,
        }
    }
}

impl Target {
    /// The path as the user knows it: `~/.bashrc` or `/etc/fstab`.
    pub fn shown(&self) -> String {
        match self {
            Self::Home(path) => path.to_string(),
            Self::Root(path) => path.to_string(),
        }
    }

    /// The last component, which names the private copy.
    pub fn file_name(&self) -> &str {
        last_component(match self {
            Self::Home(path) => path.as_str(),
            Self::Root(path) => path.as_str(),
        })
    }
}

impl Searchable for EntryRow {
    fn texts(&self) -> impl Iterator<Item = &str> {
        [self.name.as_str(), self.path.as_str()]
            .into_iter()
            .chain(self.description.as_deref())
    }
}

/// The rows of the page.
///
/// Every section with something to show, its files and folders, and the
/// files of the folders in `expanded`. With a `search`, only what matches
/// it (name, path, description or a file in a folder, whatever the case),
/// and matching folders show their files.
pub fn rows(
    catalog: &ConfigFileCatalog,
    listing: &Listing,
    expanded: &BTreeSet<EntryId>,
    search: &str,
) -> Vec<Row> {
    let needle = Needle::new(search);
    let mut rows = Vec::new();

    for section in catalog.sections() {
        let entries: Vec<EntryRow> = section
            .entries()
            .iter()
            .filter_map(|entry| Some((entry, listing.get(entry.id())?)))
            .flat_map(|(entry, found)| entry_rows(entry, found, expanded, &needle))
            .collect();

        if entries.is_empty() {
            continue;
        }

        rows.push(Row::Section {
            id: section.id().clone(),
            title: section.title().to_owned(),
            icon: section.icon().to_owned(),
        });
        rows.extend(entries.into_iter().map(Row::Entry));
    }

    rows
}

/// The file behind a row's `key`, when the catalog lists it and the
/// system has it. A file of a folder must be one the listing found, so a
/// key can never name a file the page did not show.
pub fn target(catalog: &ConfigFileCatalog, listing: &Listing, key: &ConfigKey) -> Option<Target> {
    let entry = catalog.entry(&key.entry)?;

    match (listing.get(&key.entry)?, &key.file) {
        (Found::File { link: _ }, None) => Some(location(entry)),
        (Found::Folder(files), Some(file)) if files.contains(file) => match entry.location() {
            ConfigEntryLocation::Home(folder) => folder.join(file.as_str()).ok().map(Target::Home),
            ConfigEntryLocation::Root(folder) => folder.join(file.as_str()).ok().map(Target::Root),
        },
        (Found::File { link: _ } | Found::Folder(_), Some(_) | None) => None,
    }
}

/// The root-owned file behind a row's `key` whose text the page shows
/// without an edit: a read-only entry of the catalog, or a file of its
/// folder, that the page shows and whose link the helper follows.
pub fn view_target(
    catalog: &ConfigFileCatalog,
    listing: &Listing,
    key: &ConfigKey,
) -> Option<ConfigFilePath> {
    if !catalog.entry(&key.entry)?.is_read_only() {
        return None;
    }

    if let Some(Found::File { link: Some(link) }) = listing.get(&key.entry)
        && link.refusal.is_some()
    {
        return None;
    }

    match target(catalog, listing, key)? {
        Target::Root(path) => Some(path),
        Target::Home(_) => None,
    }
}

/// The editor for the copy: what `$VISUAL` names, else what `$EDITOR`
/// names, else the first fallback, each only when it is `installed`. The
/// variables only pick from the closed list, their text is never run.
pub fn choose_editor<F>(visual: Option<&str>, editor: Option<&str>, installed: F) -> Option<Editor>
where
    F: Fn(Editor) -> bool,
{
    [visual, editor]
        .into_iter()
        .flatten()
        .filter_map(Editor::from_variable)
        .chain(Editor::FALLBACKS)
        .find(|candidate| installed(*candidate))
}

/// The editor on the copy, as one user step in the Console.
#[must_use = "a plan does nothing until it is run"]
pub fn edit_plan(editor: Editor, copy: EditCopy) -> Plan {
    Plan::user(UserAction::EditFile { editor, copy })
}

/// The write-back: one root step for a root-owned file, one step of the
/// user for a file of the user.
#[must_use = "a plan does nothing until it is run"]
pub fn write_plan(write: EditWrite) -> Plan {
    match write {
        EditWrite::Root(write) => Plan::root(RootAction::WriteConfigFile { write }),
        EditWrite::Home(write) => Plan::user(UserAction::WriteHomeFile { write }),
    }
}

fn location(entry: &ConfigEntry) -> Target {
    match entry.location() {
        ConfigEntryLocation::Home(path) => Target::Home(path.clone()),
        ConfigEntryLocation::Root(path) => Target::Root(path.clone()),
    }
}

fn entry_rows(
    entry: &ConfigEntry,
    found: &Found,
    expanded: &BTreeSet<EntryId>,
    needle: &Needle,
) -> Vec<EntryRow> {
    let target = location(entry);
    let read_only = entry.is_read_only();
    let open = expanded.contains(entry.id()) || !needle.is_empty();
    let kind = match found {
        Found::File { link } => EntryKind::File {
            action: action(
                &target,
                read_only,
                link.as_ref().and_then(|link| link.refusal),
            ),
            link: link.clone(),
        },
        Found::Folder(files) => EntryKind::Folder {
            expanded: open,
            count: files.len(),
        },
    };

    let row = EntryRow {
        key: ConfigKey::entry(entry.id().clone()),
        kind,
        name: entry.name().to_owned(),
        path: target.shown(),
        description: entry.description().map(str::to_owned),
        url: entry.url().map(str::to_owned),
        admin: matches!(target, Target::Root(_)),
        read_only,
    };

    let own_match = needle.finds(&row);

    match found {
        Found::File { link: _ } if own_match => vec![row],
        Found::File { link: _ } => Vec::new(),
        Found::Folder(files) => {
            let shown: Vec<&ConfigFileName> = files
                .iter()
                .filter(|file| own_match || needle.is_in(file.as_str()))
                .collect();

            if shown.is_empty() {
                return Vec::new();
            }

            let children: Vec<EntryRow> = shown
                .into_iter()
                .filter(|_| open)
                .map(|file| EntryRow {
                    key: ConfigKey::file(entry.id().clone(), file.clone()),
                    kind: EntryKind::Child {
                        action: action(&target, read_only, None),
                    },
                    name: file.to_string(),
                    path: format!("{}/{file}", row.path),
                    description: row.description.clone(),
                    url: row.url.clone(),
                    admin: row.admin,
                    read_only,
                })
                .collect();

            core::iter::once(row).chain(children).collect()
        }
    }
}

/// A root-owned file is edited, or viewed when it is read-only, unless
/// it is a link the helper refuses. A file of the user is always edited:
/// its write follows links as the user, so no link is refused.
const fn action(target: &Target, read_only: bool, refusal: Option<FetchRefusal>) -> Option<Action> {
    match (target, read_only, refusal) {
        (Target::Root(_), _, Some(_)) => None,
        (Target::Root(_), true, None) => Some(Action::View),
        (Target::Root(_), false, None) | (Target::Home(_), _, _) => Some(Action::Edit),
    }
}

fn last_component(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

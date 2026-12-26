mod actions;
mod editors;
mod links;
mod targets;

use std::collections::BTreeSet;

use toolbox_catalog::ConfigFileCatalog;
use toolbox_plan::{
    ConfigFilePath, ConfigText, ConfigWrite, EditCopy, Editor, EntryId, FetchRefusal, HomePath,
    HomeWrite, PlannedAction, RootAction, UserAction, WebUrl, WritableConfigPath,
};

use super::session::EditWrite;
use super::{
    Action, ConfigKey, EntryKind, EntryRow, Found, Link, Listing, Row, choose_editor, edit_plan,
    rows, write_plan,
};
use crate::test_support::{entry_id, file_names};

const CATALOG: &str = r#"
[[section]]
id = "boot"
title = "Bootloader"
icon = "system-reboot"

[[section.entry]]
id = "grub"
name = "GRUB default"
path = "/etc/default/grub"
description = "GRUB configuration variables"
url = "https://wiki.archlinux.org/title/GRUB"

[[section.entry]]
id = "mkinitcpio"
name = "mkinitcpio config"
path = "/etc/mkinitcpio.conf"

[[section]]
id = "system"
title = "System"
icon = "preferences-system"

[[section.entry]]
id = "resolv-config"
name = "resolv config"
path = "/etc/resolv.conf"

[[section.entry]]
id = "modprobe"
name = "modprobe.d"
path = "/etc/modprobe.d"
description = "Kernel module options"
url = "https://wiki.archlinux.org/title/Kernel_module"
directory = true

[[section]]
id = "user"
title = "User environment"
icon = "utilities-terminal"

[[section.entry]]
id = "bash"
name = "Bash"
path = "~/.bashrc"

[[section.entry]]
id = "units"
name = "User systemd units"
path = "~/.config/systemd/user"
directory = true
"#;

fn catalog() -> ConfigFileCatalog {
    ConfigFileCatalog::parse(CATALOG, "test.toml").unwrap()
}

/// GRUB's file, a linked `resolv.conf`, two module files, the shell's file
/// and one user unit. `mkinitcpio.conf` is missing.
fn listing() -> Listing {
    let mut listing = Listing::default();

    listing.insert(entry_id("grub"), Found::File { link: None });
    listing.insert(
        entry_id("resolv-config"),
        Found::File {
            link: Some(Link::refused(
                "/run/systemd/resolve/stub-resolv.conf",
                FetchRefusal::Outside,
            )),
        },
    );
    listing.insert(
        entry_id("modprobe"),
        Found::Folder(file_names(&["amdgpu.conf", "nvidia.conf"])),
    );
    listing.insert(entry_id("bash"), Found::File { link: None });
    listing.insert(
        entry_id("units"),
        Found::Folder(file_names(&["sync.service"])),
    );
    listing
}

fn shown(search: &str, expanded: &[&str]) -> Vec<Row> {
    let expanded: BTreeSet<EntryId> = expanded.iter().map(|id| entry_id(id)).collect();

    rows(&catalog(), &listing(), &expanded, search)
}

fn key(text: &str) -> ConfigKey {
    text.parse().unwrap()
}

/// The key's text, or the section's id for a heading.
fn key_of(row: &Row) -> String {
    match row {
        Row::Section {
            id,
            title: _,
            icon: _,
        } => id.to_string(),
        Row::Entry(entry) => entry.key.to_string(),
    }
}

fn entry<'rows>(rows: &'rows [Row], key: &str) -> &'rows EntryRow {
    rows.iter()
        .find_map(|row| match row {
            Row::Entry(entry) if entry.key.to_string() == key => Some(entry),
            Row::Entry(_)
            | Row::Section {
                id: _,
                title: _,
                icon: _,
            } => None,
        })
        .unwrap()
}

fn keys(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let kind = match row {
                Row::Section {
                    id: _,
                    title: _,
                    icon: _,
                } => "section",
                Row::Entry(entry) => match entry.kind {
                    EntryKind::File { action: _, link: _ } => "file",
                    EntryKind::Folder {
                        expanded: _,
                        count: _,
                    } => "folder",
                    EntryKind::Child { action: _ } => "child",
                },
            };

            format!("{kind} {}", key_of(row))
        })
        .collect()
}

#[test]
fn only_existing_files_show_under_their_sections() {
    let rows = shown("", &[]);

    assert_eq!(
        keys(&rows),
        [
            "section boot",
            "file grub",
            "section system",
            "file resolv-config",
            "folder modprobe",
            "section user",
            "file bash",
            "folder units",
        ]
    );
}

#[test]
fn a_section_without_existing_files_is_hidden() {
    let mut listing = Listing::default();

    listing.insert(entry_id("bash"), Found::File { link: None });

    let rows = rows(&catalog(), &listing, &BTreeSet::new(), "");

    assert_eq!(keys(&rows), ["section user", "file bash"]);
    assert_eq!(
        super::rows(&catalog(), &Listing::default(), &BTreeSet::new(), ""),
        []
    );
}

#[test]
fn a_folder_without_files_is_hidden() {
    let mut listing = Listing::default();

    listing.insert(entry_id("modprobe"), Found::Folder(Vec::new()));
    listing.insert(entry_id("bash"), Found::File { link: None });

    for search in ["", "modprobe"] {
        assert!(
            !rows(&catalog(), &listing, &BTreeSet::new(), search)
                .iter()
                .any(|row| key_of(row) == "modprobe"),
            "{search}"
        );
    }
}

#[test]
fn an_expanded_folder_lists_its_files() {
    let rows = shown("", &["modprobe", "units"]);

    assert_eq!(
        keys(&rows),
        [
            "section boot",
            "file grub",
            "section system",
            "file resolv-config",
            "folder modprobe",
            "child modprobe/amdgpu.conf",
            "child modprobe/nvidia.conf",
            "section user",
            "file bash",
            "folder units",
            "child units/sync.service",
        ]
    );

    let child = entry(&rows, "modprobe/nvidia.conf");

    assert_eq!(
        (
            child.name.as_str(),
            child.path.as_str(),
            child.action(),
            child.admin
        ),
        (
            "nvidia.conf",
            "/etc/modprobe.d/nvidia.conf",
            Some(Action::Edit),
            true
        )
    );

    assert_eq!(
        (
            child.description.as_deref(),
            child.url.as_ref().map(WebUrl::as_str)
        ),
        (
            Some("Kernel module options"),
            Some("https://wiki.archlinux.org/title/Kernel_module")
        )
    );

    let unit = entry(&rows, "units/sync.service");

    assert_eq!(
        (unit.path.as_str(), unit.action(), unit.admin),
        (
            "~/.config/systemd/user/sync.service",
            Some(Action::Edit),
            false
        )
    );
}

#[test]
fn the_search_looks_at_names_paths_descriptions_and_folder_files() {
    assert_eq!(keys(&shown("grub", &[])), ["section boot", "file grub"]);
    assert_eq!(
        keys(&shown("  BASHRC ", &[])),
        ["section user", "file bash"]
    );
    assert_eq!(
        keys(&shown("variables", &[])),
        ["section boot", "file grub"]
    );
    assert_eq!(
        keys(&shown("nvidia", &[])),
        [
            "section system",
            "folder modprobe",
            "child modprobe/nvidia.conf",
        ]
    );
    assert_eq!(
        keys(&shown("module options", &[])),
        [
            "section system",
            "folder modprobe",
            "child modprobe/amdgpu.conf",
            "child modprobe/nvidia.conf",
        ]
    );
    assert_eq!(shown("no such file", &[]), []);
}

#[test]
fn the_editor_comes_from_the_variables_only_as_a_pick_from_the_list() {
    let all = |_| true;
    let only = |wanted: &'static [Editor]| move |editor| wanted.contains(&editor);

    assert_eq!(
        choose_editor(Some("nvim"), Some("nano"), all),
        Some(Editor::Neovim)
    );
    assert_eq!(
        choose_editor(Some("code --wait"), Some("vim"), all),
        Some(Editor::Vim)
    );
    assert_eq!(
        choose_editor(Some("kate"), Some("sh -c evil"), all),
        Some(Editor::Micro)
    );
    assert_eq!(choose_editor(None, None, all), Some(Editor::Micro));
    assert_eq!(
        choose_editor(None, None, only(&[Editor::Nano, Editor::Vi])),
        Some(Editor::Nano)
    );
    assert_eq!(
        choose_editor(None, None, only(&[Editor::Vi])),
        Some(Editor::Vi)
    );
    assert_eq!(
        choose_editor(Some("helix"), Some("nvim"), only(&[Editor::Neovim])),
        Some(Editor::Neovim)
    );
    assert_eq!(
        choose_editor(Some("emacs"), None, only(&[Editor::Vim])),
        None
    );
    assert_eq!(choose_editor(Some("vim"), Some("vim"), |_| false), None);
}

#[test]
fn the_plans_are_one_user_step_and_one_root_step() {
    let copy = EditCopy::new("/run/user/1000/garuda-toolbox/edit/7-a/grub").unwrap();
    let edit = edit_plan(Editor::Micro, copy.clone());

    assert_eq!(
        edit.steps()
            .iter()
            .map(|step| &step.action)
            .collect::<Vec<_>>(),
        [&PlannedAction::User(UserAction::EditFile {
            editor: Editor::Micro,
            copy
        })]
    );

    let text = ConfigText::new("a\n").unwrap();
    let write = ConfigWrite::new(
        WritableConfigPath::try_from(ConfigFilePath::new("/etc/default/grub").unwrap()).unwrap(),
        text.clone(),
        text.fingerprint(),
    );

    assert_eq!(
        write_plan(EditWrite::Root(write.clone()))
            .steps()
            .iter()
            .map(|step| &step.action)
            .collect::<Vec<_>>(),
        [&PlannedAction::Root(RootAction::WriteConfigFile { write })]
    );
}

#[test]
fn a_file_of_the_user_is_written_back_as_the_user() {
    let text = ConfigText::new("a\n").unwrap();
    let write = HomeWrite {
        path: HomePath::new(".bashrc").unwrap(),
        original: text.fingerprint(),
        content: text,
    };

    assert_eq!(
        write_plan(EditWrite::Home(write.clone()))
            .steps()
            .iter()
            .map(|step| &step.action)
            .collect::<Vec<_>>(),
        [&PlannedAction::User(UserAction::WriteHomeFile { write })]
    );
}

//! What a row offers: root-owned files and files of the user are edited,
//! and what hands out root or the accounts is only viewed.

use std::collections::BTreeSet;

use toolbox_catalog::{ConfigFileCatalog, SectionId};
use toolbox_plan::WebUrl;

use super::super::{Action, EntryKind, Found, Link, Listing, Row, rows, view_target};
use super::{CATALOG, entry, key_of, shown};
use crate::test_support::{entry_id, file_names};

const READ_ONLY: &str = r#"
[[section]]
id = "accounts"
title = "Users and authentication"
icon = "system-users"

[[section.entry]]
id = "passwd"
name = "Passwd"
path = "/etc/passwd"
read_only = true

[[section.entry]]
id = "pam"
name = "PAM"
path = "/etc/pam.d"
directory = true
read_only = true
"#;

#[test]
fn rows_say_how_a_file_opens_and_who_owns_it() {
    let rows = shown("", &[]);
    let row = |key: &str| entry(&rows, key);

    let grub = row("grub");

    assert_eq!(
        (
            grub.action(),
            grub.admin,
            grub.link().is_some(),
            grub.path.as_str()
        ),
        (Some(Action::Edit), true, false, "/etc/default/grub")
    );
    assert_eq!(grub.name, "GRUB default");
    assert_eq!(
        grub.description.as_deref(),
        Some("GRUB configuration variables")
    );
    assert_eq!(
        grub.url.as_ref().map(WebUrl::as_str),
        Some("https://wiki.archlinux.org/title/GRUB")
    );
    assert!(!grub.read_only);

    let bash = row("bash");

    assert_eq!(
        (bash.action(), bash.admin, bash.path.as_str()),
        (Some(Action::Edit), false, "~/.bashrc")
    );

    let linked = row("resolv-config");

    assert_eq!(
        (linked.action(), linked.admin, linked.link().is_some()),
        (None, true, true)
    );

    assert_eq!(
        rows[0],
        Row::Section {
            id: SectionId::new("boot").unwrap(),
            title: "Bootloader".to_owned(),
            icon: "system-reboot".to_owned(),
        }
    );

    let folder = row("modprobe");

    assert_eq!(
        (folder.action(), &folder.kind),
        (
            None,
            &EntryKind::Folder {
                expanded: false,
                count: 2
            }
        )
    );
}

fn read_only() -> (ConfigFileCatalog, Listing) {
    let catalog = ConfigFileCatalog::parse(&format!("{CATALOG}{READ_ONLY}"), "test.toml").unwrap();
    let mut listing = Listing::default();

    listing.insert(entry_id("passwd"), Found::File { link: None });
    listing.insert(entry_id("pam"), Found::Folder(file_names(&["su"])));
    listing.insert(entry_id("grub"), Found::File { link: None });
    listing.insert(entry_id("bash"), Found::File { link: None });
    (catalog, listing)
}

/// The page shows these files but the helper never writes them, so no
/// row offers an edit that could only fail. Their text is shown instead.
#[test]
fn a_read_only_file_and_the_files_of_a_read_only_folder_are_viewed() {
    let (catalog, listing) = read_only();

    let rows = rows(&catalog, &listing, &BTreeSet::from([entry_id("pam")]), "");
    let shown: Vec<_> = rows
        .iter()
        .filter_map(|row| match row {
            Row::Entry(entry) => Some((key_of(row), entry.action(), entry.admin, entry.read_only)),
            Row::Section {
                id: _,
                title: _,
                icon: _,
            } => None,
        })
        .collect();

    assert_eq!(
        shown,
        [
            ("grub".to_owned(), Some(Action::Edit), true, false),
            ("bash".to_owned(), Some(Action::Edit), false, false),
            ("passwd".to_owned(), Some(Action::View), true, true),
            ("pam".to_owned(), None, true, true),
            ("pam/su".to_owned(), Some(Action::View), true, true),
        ]
    );
}

#[test]
fn only_a_read_only_file_the_page_shows_is_viewed() {
    let (catalog, mut listing) = read_only();
    let view = |found: &Listing, key: &str| {
        key.parse()
            .ok()
            .and_then(|key| view_target(&catalog, found, &key))
            .map(|path| path.as_str().to_owned())
    };

    assert_eq!(view(&listing, "passwd").as_deref(), Some("/etc/passwd"));
    assert_eq!(view(&listing, "pam/su").as_deref(), Some("/etc/pam.d/su"));

    for key in [
        "grub",
        "bash",
        "pam",
        "pam/sudo",
        "../etc/shadow",
        "shadow",
        "",
    ] {
        assert_eq!(view(&listing, key), None, "{key}");
    }

    // The helper refuses what the link leads to, so there is nothing to see.
    listing.insert(
        entry_id("passwd"),
        Found::File {
            link: Some(Link::refused(
                "/nix/store/passwd",
                toolbox_plan::FetchRefusal::Outside,
            )),
        },
    );

    let rows = rows(&catalog, &listing, &BTreeSet::new(), "passwd");

    assert_eq!(view(&listing, "passwd"), None);
    assert_eq!(entry(&rows, "passwd").action(), None);
}

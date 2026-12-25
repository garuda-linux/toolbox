mod dialogs;
mod focus;
mod low_window;
mod review_place;
mod rows;
mod status;
mod wiki;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_catalog::ConfigFileCatalog;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::configs::Diff;
use toolbox_core::features::configs::session::{Changes, Compared, EditedFile, Fetched, Session};
use toolbox_core::features::configs::viewing::{Viewed, Viewing};
use toolbox_plan::{
    ConfigFilePath, ConfigText, EditCopy, Editor, FetchRefusal, WritableConfigPath,
};
use toolbox_state::configs::{Found, Link, Listing};

use super::ConfigsPage;
use crate::command::{Command, ConfigsCommand};
use crate::configs::Configs;
use crate::page_service::Services;
use crate::testing::{PageFixture, PageState};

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
id = "resolv-config"
name = "resolv config"
path = "/etc/resolv.conf"

[[section]]
id = "system"
title = "System"
icon = "preferences-system"

[[section.entry]]
id = "modprobe"
name = "modprobe.d"
path = "/etc/modprobe.d"
directory = true

[[section.entry]]
id = "sudoers"
name = "sudoers"
path = "/etc/sudoers"
read_only = true

[[section.entry]]
id = "bash"
name = "Bash"
path = "~/.bashrc"
"#;

type Shown = Harness<'static, PageState<ConfigsPage>>;

fn path(text: &str) -> ConfigFilePath {
    ConfigFilePath::new(text).unwrap()
}

fn edited(text: &str) -> EditedFile {
    WritableConfigPath::try_from(path(text)).unwrap().into()
}

fn text(content: &str) -> ConfigText {
    ConfigText::new(content).unwrap()
}

fn catalog() -> ConfigFileCatalog {
    ConfigFileCatalog::parse(CATALOG, "test.toml").unwrap()
}

fn listing() -> Listing {
    let mut listing = Listing::default();
    listing.insert("grub".parse().unwrap(), Found::File { link: None });
    listing.insert(
        "resolv-config".parse().unwrap(),
        Found::File {
            link: Some(Link::refused(
                "/run/systemd/resolve/stub-resolv.conf",
                FetchRefusal::Outside,
            )),
        },
    );
    listing.insert(
        "modprobe".parse().unwrap(),
        Found::Folder(vec![
            "audio.conf".parse().unwrap(),
            "nvidia.conf".parse().unwrap(),
        ]),
    );
    listing.insert("sudoers".parse().unwrap(), Found::File { link: None });
    listing.insert("bash".parse().unwrap(), Found::File { link: None });
    listing
}

pub fn reviewing() -> Session {
    reviewing_of(edited("/etc/default/grub"))
}

pub fn reviewing_of(file: EditedFile) -> Session {
    reviewing_with(
        file,
        Changes {
            original: text("GRUB_TIMEOUT=5\n"),
            edited: text("GRUB_TIMEOUT=2\n"),
            rows: Diff::new("GRUB_TIMEOUT=5\n", "GRUB_TIMEOUT=2\n").rows(),
            added: 1,
            removed: 1,
        },
    )
}

pub fn reviewing_with(file: EditedFile, changes: Changes) -> Session {
    let mut session = Session::default();
    session.start(file.clone()).unwrap();
    session.fetched(Ok(Fetched {
        editor: Editor::Micro,
        copy: EditCopy::new("/run/user/1000/garuda-toolbox/edit/7-a/grub").unwrap(),
        original: changes.original.clone(),
        target: file,
    }));
    session.plan_started();
    session.plan_finished(PlanEnd::Succeeded);
    session.compared(Ok(Compared::Changed(changes)));
    session
}

pub fn viewing() -> Viewing {
    viewing_of("root ALL=(ALL:ALL) ALL\n")
}

pub fn viewing_of(content: &str) -> Viewing {
    let mut viewing = Viewing::default();
    let number = viewing.start(path("/etc/sudoers")).unwrap();
    viewing.read(
        number,
        Ok(Viewed {
            path: path("/etc/sudoers"),
            content: toolbox_text::OutsideText::keep_lines(content),
        }),
    );
    viewing
}

pub fn page(configs: Configs) -> Shown {
    let mut harness = PageFixture {
        services: Services {
            configs,
            ..Services::default()
        },
        ..PageFixture::default()
    }
    .harness(ConfigsPage::default());

    harness.run();
    harness
}

pub fn listed() -> Configs {
    Configs::showing(catalog(), listing())
}

pub fn sent(harness: &Shown) -> Vec<Command> {
    harness.state().fixture.sent()
}

#[test]
fn the_files_show_by_section_with_their_status() {
    let harness = page(listed());

    for label in [
        "Bootloader",
        "System",
        "GRUB default",
        "/etc/default/grub",
        "2 files",
    ] {
        assert!(shows(&harness, label), "{label}");
    }

    let locks = harness
        .get_all_by_label("Saving asks for an administrator password")
        .count();

    assert_eq!(locks, 2, "the grub file and the modprobe.d folder");
    assert!(shows(
        &harness,
        "Only shown here: it decides who may administer the system or what runs as root"
    ));
    assert!(shows(
        &harness,
        "Not edited here: the link leads out of the system's configuration folders, to a file of a package or a generated one"
    ));
}

#[test]
fn system_and_home_files_are_edited_a_guarded_one_viewed_and_a_home_one_opened_in_its_app() {
    let mut harness = page(listed());

    for edit in harness.get_all_by_label_contains("Edit, ") {
        edit.click();
    }

    harness.run();
    harness.get_by_label_contains("View, ").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "More actions for Bash")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Open in App")
        .click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [
            Command::from(ConfigsCommand::Edit("grub".parse().unwrap())),
            Command::from(ConfigsCommand::Edit("bash".parse().unwrap())),
            Command::from(ConfigsCommand::View("sudoers".parse().unwrap())),
            Command::from(ConfigsCommand::Open("bash".parse().unwrap())),
        ]
    );
}

#[test]
fn a_folder_shows_its_files_once_opened() {
    let mut harness = page(listed());

    assert!(!shows(&harness, "audio.conf"));

    harness.get_by_label_contains("Show the Files, ").click();
    harness.run();

    assert!(shows(&harness, "audio.conf"));

    assert_eq!(harness.query_all_by_label_contains("Edit, ").count(), 4);
}

fn searching(text: &str) -> Shown {
    let mut harness = page(listed());
    harness.get_by_label("Search configuration files").click();
    harness.run();
    harness
        .get_by_label("Search configuration files")
        .type_text(text);
    harness.run();
    harness
}

#[test]
fn a_long_search_without_a_match_keeps_clear_search_in_sight() {
    let harness = searching(&"a".repeat(20_000));

    let title = format!("Nothing matches “{}…”", "a".repeat(40));
    assert!(shows(&harness, &title));
    let button = harness
        .query_all_by_role_and_label(Role::Button, "Clear Search")
        .last()
        .expect("the empty state's button")
        .rect();

    let window = harness.ctx.content_rect();
    assert!(window.contains_rect(button), "{button:?} in {window:?}");
}

#[test]
fn a_search_without_a_match_says_so() {
    let harness = searching("klingon");

    assert!(shows(&harness, "Nothing matches “klingon”"));

    // The search field's own clear button and the empty state's one.
    assert_eq!(
        harness
            .query_all_by_role_and_label(Role::Button, "Clear Search")
            .count(),
        2
    );
}

#[test]
fn before_the_first_look_placeholder_rows_wait() {
    let harness = page(Configs::default());

    assert!(
        harness
            .query_by_role_and_label(Role::ProgressIndicator, "Looking for configuration files…")
            .is_some()
    );
}

/// Any node with the label counts, a dialog's or a row's name included.
pub fn shows(harness: &Shown, label: &str) -> bool {
    harness.query_all_by_label(label).next().is_some()
}

#[test]
fn a_file_with_nothing_to_say_has_no_empty_line_under_its_path() {
    let harness = page(listed());
    let height = |name| {
        harness
            .get_by_role_and_label(Role::ListItem, name)
            .rect()
            .height()
    };

    // The root row's sentence is its lock mark, so both rows are as tall as
    // their title and path, and neither keeps an empty line.
    assert!(
        (height("Bash") - height("GRUB default")).abs() < 1.0,
        "Bash is {} tall, GRUB default {}",
        height("Bash"),
        height("GRUB default")
    );
}

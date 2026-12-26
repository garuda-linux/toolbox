//! What the palette finds beside pages, commands, apps and packages.

use std::path::Path;
use std::sync::Arc;

use toolbox_catalog::ConfigFileCatalog;
use toolbox_plan::UnitName;
use toolbox_state::configs::Listing;
use toolbox_state::services::{ActiveState, FileState, Reload, UnitInfo};

use crate::catalogs::Catalogs;
use crate::command::{Command, Reveal, UiCommand};
use crate::configs::Configs;
use crate::page::PageId;
use crate::page_service::Services;
use crate::shell::palette::found::{Pick, Section, cached};
use crate::testing::PageFixture;
use crate::units::{UnitListing, UnitLists, Units};

fn unit(name: &str, description: &str) -> UnitInfo {
    UnitInfo {
        name: UnitName::new(name).unwrap(),
        description: toolbox_text::plain(description),
        active: ActiveState::Inactive,
        sub_state: "dead".to_owned(),
        file_state: FileState::Disabled,
        reload: Reload::Unknown,
        file: None,
    }
}

fn fixture() -> PageFixture {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog");
    let units = UnitLists {
        system: UnitListing::Loaded(Arc::new(vec![
            unit("sshd-unix-export.socket", "OpenSSH Server Socket"),
            unit("sshd.service", "OpenSSH Daemon"),
        ])),
        user: UnitListing::NotLoaded,
    };

    PageFixture {
        catalogs: Catalogs::load(&dir),
        services: Services {
            units: Units::showing(units),
            configs: Configs::showing(ConfigFileCatalog::load(&dir).unwrap(), Listing::default()),
            ..Services::default()
        },
        ..PageFixture::default()
    }
}

/// The names and picks of the first rows, which Enter and a few arrow keys reach.
fn first(query: &str) -> Vec<(String, Pick)> {
    let ctx = egui::Context::default();
    cached(&mut None, &ctx, &fixture().context(), query, &[])
        .iter()
        .take(6)
        .map(|row| (row.name.clone(), row.pick.clone()))
        .collect()
}

fn opens(page: PageId) -> Pick {
    Pick::Run(Command::Ui(UiCommand::Navigate(page)))
}

fn lists(page: PageId, search: &str) -> Pick {
    let search = search.to_owned();
    Pick::Run(Reveal::Listed { page, search }.into())
}

#[test]
fn a_word_for_a_task_leads_to_its_page() {
    for (query, page) in [
        ("wifi", PageId::Network),
        ("wi-fi", PageId::Network),
        ("password", PageId::Users),
        ("grub", PageId::Boot),
    ] {
        let found = first(query);

        assert!(
            found.iter().any(|(_, pick)| *pick == opens(page)),
            "{query}: {found:?}"
        );
    }
}

#[test]
fn settings_services_and_files_are_found_on_their_pages() {
    for (query, name, page) in [
        ("dns", "DNS server", PageId::SystemSettings),
        ("wifi", "Wi-Fi backend", PageId::SystemSettings),
        ("jack", "JACK", PageId::Components),
        ("openssh", "sshd.service", PageId::Services),
        ("pacman.conf", "pacman config", PageId::Configs),
    ] {
        let found = first(query);

        assert!(
            found.contains(&(name.to_owned(), lists(page, name))),
            "{query}: {found:?}"
        );
    }
}

/// systemctl takes the name without its ending too.
#[test]
fn a_service_named_without_its_ending_comes_first() {
    let found = first("sshd");
    let sshd = "sshd.service";

    assert_eq!(
        found.first(),
        Some(&(sshd.to_owned(), lists(PageId::Services, sshd)))
    );
}

#[test]
fn the_apps_own_settings_are_found() {
    let found = first("theme");

    assert!(
        found
            .iter()
            .any(|(_, pick)| *pick == opens(PageId::Settings)),
        "{found:?}"
    );
}

/// The guide is English in every language.
#[test]
fn a_guide_page_named_as_its_app_page_is_left_out_in_german_too() {
    for language in ["en-US", "de-DE"] {
        let ctx = egui::Context::default();
        crate::i18n::set_language(&ctx, &language.parse().unwrap());
        let found = cached(&mut None, &ctx, &fixture().context(), "kernels", &[]);

        assert!(
            found.iter().all(|row| row.section != Section::Guide),
            "{language}"
        );
    }
}

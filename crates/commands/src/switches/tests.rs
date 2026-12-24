use toolbox_catalog::{SectionId, ToggleCatalog};
use toolbox_cli::args::TogglePage;
use toolbox_cli::output::{Paint, Style};
use toolbox_plan::{EntryId, Toggle};
use toolbox_services::catalogs::{Catalogs, Toggles};

use super::{shown, text, unread, unread_note};
use crate::lists::ToggleRow;

const CATALOG: &str = r#"
[[section]]
id = "containers"
title = "Containers"
icon = "x"

[[section.entry]]
id = "docker"
title = "Docker"
description = "The engine."
check = { package = "docker" }
also = [{ package = "docker-compose" }, { service = "docker.socket" }]

[[section.entry]]
id = "podman"
title = "Podman"
description = "The other engine."
check = { package = "podman" }
"#;

fn row(id: &str, state: Option<Toggle>) -> ToggleRow {
    ToggleRow {
        page: "components",
        section: SectionId::new("containers").unwrap(),
        id: EntryId::new(id).unwrap(),
        name: id.to_owned(),
        state,
        available: true,
    }
}

#[test]
fn a_switch_shows_its_page_its_state_and_what_it_brings() {
    let catalog = ToggleCatalog::parse(CATALOG, "components.toml").unwrap();
    let docker = row("docker", Some(Toggle::On));
    let shown = shown(
        &docker,
        catalog.entry(&EntryId::new("docker").unwrap()).unwrap(),
    );

    assert_eq!(
        text(Paint::new(Style::Plain), &shown),
        "docker\n\n  \
         description  The engine.\n  \
         id           docker\n  \
         page         components\n  \
         section      containers\n  \
         state        on\n  \
         available    yes\n  \
         checks       package docker\n  \
         brings       docker-compose, docker.socket\n"
    );
}

#[test]
fn a_switch_that_brings_nothing_says_none() {
    let catalog = ToggleCatalog::parse(CATALOG, "components.toml").unwrap();
    let podman = row("podman", None);
    let text = text(
        Paint::new(Style::Plain),
        &shown(
            &podman,
            catalog.entry(&EntryId::new("podman").unwrap()).unwrap(),
        ),
    );

    assert!(text.contains("brings       none\n"), "{text}");
    assert!(text.contains("state        unknown\n"), "{text}");
}

#[test]
fn the_json_is_the_row_of_the_list_and_what_the_catalog_says() {
    let catalog = ToggleCatalog::parse(CATALOG, "components.toml").unwrap();
    let docker = row("docker", Some(Toggle::Off));
    let shown = shown(
        &docker,
        catalog.entry(&EntryId::new("docker").unwrap()).unwrap(),
    );

    let value = serde_json::to_value(&shown).unwrap();

    assert_eq!(value["id"], "docker");
    assert_eq!(value["on"], false);
    assert_eq!(value["checks"], "package docker");
    assert_eq!(value["brings"][1], "docker.socket");
}

/// The other pages of an installed copy whose Components file is gone.
#[test]
fn a_catalog_that_did_not_load_is_named_for_its_own_page_only() {
    let folder = tempfile::tempdir().unwrap();
    let catalogs = Catalogs {
        components: Toggles::load(folder.path(), "components.toml"),
        ..Catalogs::default()
    };

    let notes = |page| -> Vec<String> { unread(&catalogs, page).map(unread_note).collect() };

    for page in [None, Some(TogglePage::Components)] {
        let [note] = &*notes(page) else {
            panic!("{:?}", notes(page));
        };

        assert!(note.contains("components.toml"), "{note}");
    }

    assert_eq!(notes(Some(TogglePage::Gaming)), Vec::<String>::new());
}

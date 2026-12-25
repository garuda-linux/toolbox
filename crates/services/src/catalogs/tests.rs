use std::ffi::OsString;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use toolbox_catalog::{COMPONENTS, CatalogError};
use toolbox_plan::EntryId;

use super::{AppCatalogs, Build, CatalogId, Toggles, catalog_dir_in};

fn source_tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog")
}

fn variable(key: &str) -> Option<OsString> {
    (key == "GARUDA_TOOLBOX_CATALOG_DIR").then(|| OsString::from("/srv/catalog"))
}

#[test]
fn the_variable_names_the_folder() {
    let dir = catalog_dir_in(variable, Build::Development);

    assert_eq!(dir, PathBuf::from("/srv/catalog"));
}

#[test]
fn a_development_build_reads_the_source_tree() {
    let dir = catalog_dir_in(|_| None, Build::Development);

    assert_eq!(dir, source_tree().canonicalize().unwrap());
}

#[test]
fn a_release_ignores_the_variable() {
    let dir = catalog_dir_in(variable, Build::Release);

    assert_eq!(dir, PathBuf::from(toolbox_catalog::INSTALLED_DIR));
}

#[test]
fn a_release_never_reads_the_source_tree() {
    let dir = catalog_dir_in(|_| None, Build::Release);

    assert_eq!(dir, PathBuf::from(toolbox_catalog::INSTALLED_DIR));
}

#[test]
fn the_components_catalog_loads() {
    let toggles = Toggles::load(&source_tree(), COMPONENTS);

    let catalog = toggles.catalog.unwrap();
    assert!(
        catalog
            .entry(&EntryId::new("pipewire-support").unwrap())
            .is_some()
    );
    assert_eq!(toggles.icon_dir, source_tree().join("icons/components"));
}

#[test]
fn a_missing_catalog_is_a_problem_not_a_stop() {
    let empty = TempDir::new().unwrap();

    let problem = Toggles::load(empty.path(), COMPONENTS).catalog.unwrap_err();

    assert!(matches!(
        problem.problems.as_slice(),
        [CatalogError::Read { path: _, error: _ }]
    ));
}

#[test]
fn every_catalog_names_a_file_that_loads() {
    for id in [
        CatalogId::Components,
        CatalogId::Gaming,
        CatalogId::Settings,
        CatalogId::Setup,
    ] {
        let toggles = Toggles::load(&source_tree(), id.file());

        assert!(toggles.catalog.is_ok(), "{}", id.as_str());
    }
}

#[test]
fn the_set_hands_out_each_catalog_and_its_edits() {
    let catalogs = super::Catalogs::load(&source_tree());

    let components = catalogs
        .get(CatalogId::Components)
        .catalog
        .as_ref()
        .unwrap();

    assert!(
        components
            .entry(&EntryId::new("pipewire-support").unwrap())
            .is_some()
    );

    // The System Tweaks catalog is the one that edits the user's config files.
    assert_ne!(catalogs.config_edits(), []);
    assert!(
        catalogs
            .get(CatalogId::Settings)
            .catalog
            .as_ref()
            .unwrap()
            .entry(&EntryId::new("profile-sync-daemon").unwrap())
            .is_some()
    );
}

#[test]
fn the_gaming_catalog_loads_with_its_pictures() {
    let catalogs = super::Catalogs::load(&source_tree());

    let gaming = catalogs.get(CatalogId::Gaming);
    let catalog = gaming.catalog.as_ref().unwrap();
    let itch = catalog
        .entry(&EntryId::new("itch-setup-bin").unwrap())
        .unwrap();

    assert!(gaming.icon_dir.join(itch.icon().unwrap()).is_file());
}

#[test]
fn an_entry_is_looked_up_by_its_picture_then_its_package() {
    let catalogs = super::Catalogs::load(&source_tree());
    let gaming = catalogs.get(CatalogId::Gaming).catalog.as_ref().unwrap();

    let heroic = gaming
        .entry(&EntryId::new("heroic-games-launcher-bin").unwrap())
        .unwrap();

    assert_eq!(
        super::icon_names(heroic),
        [
            "heroic-icon",
            "heroic-games-launcher-bin",
            "heroic-games-launcher",
            "org.kde.heroic-games-launcher",
            "org.gnome.heroic-games-launcher"
        ]
    );

    let names = catalogs.app_icon_names();
    assert!(names.contains(&"steam".to_owned()));
    assert!(
        names.is_sorted() && names.windows(2).all(|pair| pair.first() != pair.last()),
        "sorted, each once"
    );
}

#[test]
fn the_app_categories_load_together() {
    let apps = AppCatalogs::load(&source_tree());

    assert!(apps.problem.is_none());
    assert_eq!(
        apps.apps.all().next().unwrap().category.id().as_str(),
        "documents"
    );
    assert!(
        apps.apps
            .all()
            .any(|hit| hit.entry.id().as_str() == "firefox")
    );
}

#[test]
fn a_broken_category_leaves_the_others() {
    let dir = TempDir::new().unwrap();
    let apps = dir.path().join("apps");
    std::fs::create_dir_all(&apps).unwrap();
    std::fs::copy(
        source_tree().join("apps/science.toml"),
        apps.join("science.toml"),
    )
    .unwrap();

    let loaded = AppCatalogs::load(dir.path());

    assert_eq!(loaded.problem.unwrap().problems.len(), 7);
    assert!(
        loaded
            .apps
            .all()
            .all(|hit| hit.category.id().as_str() == "science")
    );
    assert!(loaded.apps.all().next().is_some());
}

#[test]
fn the_colour_schemes_and_the_reset_load_or_keep_why_they_did_not() {
    let shipped = super::Catalogs::load(&source_tree());
    assert_ne!(shipped.colour_schemes.unwrap().schemes(), []);
    assert_ne!(shipped.skel.unwrap().entries(), []);

    let empty = TempDir::new().unwrap();
    let none = super::Catalogs::load(empty.path());
    let schemes = none.colour_schemes.unwrap_err().detail();
    assert!(schemes.contains("colour-schemes.toml"), "{schemes}");
    let reset = none.skel.unwrap_err().detail();
    assert!(reset.contains("skel.toml"), "{reset}");
}

/// Both meta packages pull in a sound server that conflicts with the
/// other's, so pacman cannot install one beside the other.
#[test]
fn pulseaudio_and_pipewire_turn_each_other_off() {
    let catalog = Toggles::load(&source_tree(), COMPONENTS).catalog.unwrap();
    let id = |text| EntryId::new(text).unwrap();
    let conflicts = |text| catalog.entry(&id(text)).unwrap().conflicts().to_vec();

    assert_eq!(conflicts("pulseaudio-support"), [id("pipewire-support")]);
    assert_eq!(conflicts("pipewire-support"), [id("pulseaudio-support")]);
}

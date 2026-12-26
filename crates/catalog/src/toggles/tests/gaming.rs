use toolbox_plan::{PackageName, WebUrl};

use crate::{Check, GAMING, ToggleCatalog, source_dir};

#[test]
fn the_shipped_gaming_catalog_has_its_seven_sections() {
    let catalog = ToggleCatalog::load(&source_dir(), GAMING).unwrap();
    let sections: Vec<&str> = catalog
        .sections()
        .iter()
        .map(|section| section.id().as_str())
        .collect();

    assert_eq!(
        sections,
        [
            "launchers",
            "compatibility",
            "tools",
            "controllers",
            "games",
            "emulators",
            "misc"
        ]
    );
    assert_eq!(catalog.entries().count(), 155);

    let gamemode = catalog.entry(&crate::id("gamemode")).unwrap();

    assert_eq!(
        gamemode.also(),
        [PackageName::new("lib32-gamemode").unwrap()]
    );
    assert_eq!(
        catalog.entry(&crate::id("luxtorpeda-git")).unwrap().check(),
        &Check::Package(PackageName::new("luxtorpeda-git").unwrap())
    );
    assert_eq!(
        catalog.entry(&crate::id("steam")).unwrap().icon(),
        Some("steam.png")
    );
    assert_eq!(
        catalog.entry(&crate::id("0ad")).unwrap().url(),
        Some(&WebUrl::from_static("https://play0ad.com/"))
    );

    let linked = catalog
        .entries()
        .filter(|entry| entry.url().is_some())
        .count();

    assert_eq!(linked, 71);
}

#[test]
fn every_gaming_icon_is_in_its_folder() {
    let catalog = ToggleCatalog::load(&source_dir(), GAMING).unwrap();
    let folder = ToggleCatalog::icon_dir(&source_dir(), GAMING);
    let missing: Vec<&str> = catalog
        .entries()
        .filter_map(|entry| entry.icon())
        .filter(|icon| !folder.join(icon).is_file())
        .collect();

    assert_eq!(missing, Vec::<&str>::new());
}

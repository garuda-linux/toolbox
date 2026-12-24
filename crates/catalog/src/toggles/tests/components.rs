use toolbox_plan::{PackageName, UnitName};

use crate::{COMPONENTS, Check, Requires, ToggleCatalog, source_dir};

#[test]
fn the_shipped_components_catalog_has_its_eight_sections() {
    let catalog = ToggleCatalog::load(&source_dir(), COMPONENTS).unwrap();
    let sections: Vec<&str> = catalog
        .sections()
        .iter()
        .map(|section| section.id().as_str())
        .collect();

    assert_eq!(
        sections,
        [
            "audio",
            "virtualization",
            "containers",
            "network",
            "bluetooth",
            "printing",
            "firewall",
            "misc"
        ]
    );
    assert_eq!(catalog.entries().count(), 49);

    let compose = catalog.entry(&crate::id("docker-compose")).unwrap();

    assert_eq!(compose.title(), "Docker Compose");
    assert_eq!(
        compose.requires(),
        &Requires::Any(vec![crate::id("docker"), crate::id("podman")])
    );
    assert_eq!(
        catalog
            .entry(&crate::id("enabled-networkmanager"))
            .unwrap()
            .check(),
        &Check::Service(UnitName::new("NetworkManager.service").unwrap())
    );
    assert_eq!(
        catalog
            .entry(&crate::id("autoconnect-enabled"))
            .unwrap()
            .requires(),
        &Requires::All(vec![crate::id("autoconnect")])
    );
    assert_eq!(
        catalog.entry(&crate::id("gns")).unwrap().check(),
        &Check::Package(PackageName::new("garuda-nix-subsystem").unwrap())
    );
}

/// A pipe would block the read until a writer came.
#[test]
fn a_catalog_that_is_a_pipe_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    toolbox_fs::testing::make_fifo(&dir.path().join(COMPONENTS));

    let refused = ToggleCatalog::load(dir.path(), COMPONENTS).unwrap_err();

    assert!(refused.to_string().contains(COMPONENTS), "{refused}");
}

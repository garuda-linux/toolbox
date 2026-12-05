use toolbox_catalog::{Requires, ToggleCatalog};
use toolbox_plan::{EntryId, Toggle};

use super::super::unmet;
use super::{CATALOG, EITHER, snapshot, toggle};
use crate::{ChangeSet, Snapshot};

fn unmet_of(text: &str, id: &str, system: &Snapshot, changes: &ChangeSet) -> Requires {
    let catalog = ToggleCatalog::parse(text, "test.toml").unwrap();
    let entry = catalog.entry(&EntryId::new(id).unwrap()).unwrap();

    unmet(&catalog, entry, system, changes)
}

fn ids(names: &[&str]) -> Vec<EntryId> {
    names
        .iter()
        .map(|name| EntryId::new(*name).unwrap())
        .collect()
}

#[test]
fn an_unmet_entry_names_the_switch_it_waits_for() {
    let system = snapshot(&[], &[], &[]);

    assert_eq!(
        unmet_of(CATALOG, "docker-service", &system, &ChangeSet::default()),
        Requires::All(ids(&["docker"]))
    );
}

#[test]
fn of_an_any_requirement_every_switch_would_do() {
    let system = snapshot(&[], &[], &[]);

    assert_eq!(
        unmet_of(EITHER, "distrobox", &system, &ChangeSet::default()),
        Requires::Any(ids(&["docker", "podman"]))
    );
}

#[test]
fn a_met_requirement_names_nothing_also_when_it_is_queued() {
    let system = snapshot(&[], &[], &[]);
    let mut changes = ChangeSet::default();
    let catalog = ToggleCatalog::parse(CATALOG, "test.toml").unwrap();

    toggle(&catalog, "docker", Toggle::On, &system, &mut changes).unwrap();

    assert_eq!(
        unmet_of(CATALOG, "docker-service", &system, &changes),
        Requires::Nothing
    );
}

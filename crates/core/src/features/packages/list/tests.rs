use std::collections::BTreeSet;

use toolbox_plan::{PackageName, Toggle};
use toolbox_state::packages::{
    IndexEntry, InstallReason, Installed, LocalNode, Origin, PackageIndex,
};
use toolbox_state::parts::{InstalledPackages, UnreadRepositories};

use super::{Catalog, Counts, Filter, RowState, row_state};
use crate::domains::Packages;
use crate::features::search::ranked::Rank;
use crate::test_support::package;
use crate::testing::features::packages::node;
use crate::{ChangeSet, Snapshot};

fn offered(text: &str, description: &str) -> IndexEntry {
    IndexEntry {
        name: package(text),
        description: toolbox_text::plain(description),
        version: "1.0-1".to_owned(),
        origin: Origin::Repository("extra".to_owned()),
        size: 1024,
        installed: None,
    }
}

fn installed(text: &str, reason: InstallReason) -> IndexEntry {
    IndexEntry {
        installed: Some(Installed {
            version: "1.0-1".to_owned(),
            reason,
        }),
        ..offered(text, &format!("About {text}"))
    }
}

/// gimp with its dependency gegl, a leftover dependency, a foreign
/// package and two packages only offered.
fn catalog() -> Catalog {
    let foreign = IndexEntry {
        origin: Origin::Foreign,
        ..installed("paru", InstallReason::Explicit)
    };

    Catalog::new(PackageIndex {
        unread: UnreadRepositories::default(),
        entries: vec![
            offered("firefox", "Standalone web browser"),
            installed("gegl", InstallReason::Dependency),
            installed("gimp", InstallReason::Explicit),
            offered("inkscape", "Vector graphics editor"),
            installed("leftover", InstallReason::Dependency),
            foreign,
        ],
        local: vec![
            node("gegl", InstallReason::Dependency, &[]),
            node("gimp", InstallReason::Explicit, &["gegl"]),
            node("leftover", InstallReason::Dependency, &[]),
            node("paru", InstallReason::Explicit, &[]),
        ],
    })
}

fn names_of(catalog: &Catalog, rows: &[usize]) -> Vec<String> {
    rows.iter()
        .map(|&row| catalog.entries()[row].name.as_str().to_owned())
        .collect()
}

fn no_updates() -> BTreeSet<PackageName> {
    BTreeSet::new()
}

#[test]
fn the_first_filter_leaves_out_what_came_along() {
    let view = catalog().view(Filter::default(), "", &no_updates());

    assert!(view.counts.explicit < view.counts.installed);
    assert_eq!(view.rows.len(), view.counts.explicit);
}

#[test]
fn installed_lists_every_installed_package_foreign_ones_too() {
    let catalog = catalog();

    let view = catalog.view(Filter::Installed, "", &no_updates());

    assert_eq!(
        names_of(&catalog, &view.rows),
        ["gegl", "gimp", "leftover", "paru"]
    );
}

#[test]
fn all_lists_every_offered_and_every_installed_package() {
    let catalog = catalog();

    let view = catalog.view(Filter::All, "", &no_updates());

    assert_eq!(view.rows.len(), 6);
}

#[test]
fn orphans_are_the_dependencies_nothing_needs() {
    let catalog = catalog();

    let view = catalog.view(Filter::Orphans, "", &no_updates());

    assert_eq!(names_of(&catalog, &view.rows), ["leftover"]);
}

#[test]
fn updates_are_the_installed_packages_with_a_pending_update() {
    let catalog = catalog();
    let updates = BTreeSet::from([package("gimp"), package("not-installed")]);
    let view = catalog.view(Filter::Updates, "", &updates);

    assert_eq!(names_of(&catalog, &view.rows), ["gimp"]);
}

#[test]
fn the_search_looks_in_names_and_descriptions_whatever_the_case() {
    let catalog = catalog();

    let by_description = catalog.view(Filter::All, "VECTOR", &no_updates());
    assert_eq!(names_of(&catalog, &by_description.rows), ["inkscape"]);

    let by_name = catalog.view(Filter::All, " gim ", &no_updates());
    assert_eq!(names_of(&catalog, &by_name.rows), ["gimp"]);
}

#[test]
fn the_counts_follow_the_search() {
    let catalog = catalog();

    assert_eq!(
        catalog
            .view(Filter::Installed, "", &BTreeSet::from([package("gimp")]))
            .counts,
        Counts {
            explicit: 2,
            installed: 4,
            updates: 1,
            orphans: 1,
            optional: 0,
            all: 6,
        }
    );
    assert_eq!(
        catalog.view(Filter::Installed, "ge", &no_updates()).counts,
        Counts {
            explicit: 0,
            installed: 1,
            updates: 0,
            orphans: 0,
            optional: 0,
            all: 1,
        }
    );
}

#[test]
fn an_entry_is_found_by_name() {
    let catalog = catalog();

    assert_eq!(
        catalog.entry(&package("inkscape")).map(|entry| entry.size),
        Some(1024)
    );
    assert!(catalog.entry(&package("nothing")).is_none());
}

#[test]
fn a_row_shows_the_installed_state_until_a_wish_is_queued() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(BTreeSet::from([package("gimp")])));
    let mut changes = ChangeSet::default();

    assert_eq!(
        row_state(&package("gimp"), &snapshot, &changes),
        RowState {
            installed: true,
            queued: None,
        }
    );

    changes.want::<Packages>(package("gimp"), Toggle::Off, &snapshot);
    changes.want::<Packages>(package("inkscape"), Toggle::On, &snapshot);

    assert_eq!(
        row_state(&package("gimp"), &snapshot, &changes),
        RowState {
            installed: true,
            queued: Some(Toggle::Off),
        }
    );
    assert_eq!(
        row_state(&package("inkscape"), &snapshot, &changes),
        RowState {
            installed: false,
            queued: Some(Toggle::On),
        }
    );
}

#[test]
fn the_aur_chip_lists_no_repository_package() {
    let catalog = catalog();
    let view = catalog.view(Filter::Aur, "", &no_updates());

    assert_eq!(view.rows, Vec::<usize>::new());
    assert_eq!(view.counts.all, 6);
}

#[test]
fn a_dependency_only_listed_as_optional_has_its_own_chip() {
    let catalog = Catalog::new(PackageIndex {
        unread: UnreadRepositories::default(),
        entries: vec![
            installed("atomicparsley", InstallReason::Dependency),
            installed("leftover", InstallReason::Dependency),
            installed("yt-dlp", InstallReason::Explicit),
        ],
        local: vec![
            node("atomicparsley", InstallReason::Dependency, &[]),
            node("leftover", InstallReason::Dependency, &[]),
            LocalNode {
                optional: vec!["atomicparsley".to_owned()],
                ..node("yt-dlp", InstallReason::Explicit, &[])
            },
        ],
    });

    let optional = catalog.view(Filter::Optional, "", &no_updates());
    let orphans = catalog.view(Filter::Orphans, "", &no_updates());

    assert_eq!(names_of(&catalog, &optional.rows), ["atomicparsley"]);
    assert_eq!(names_of(&catalog, &orphans.rows), ["leftover"]);
    assert_eq!((optional.counts.optional, optional.counts.orphans), (1, 1));
    assert_eq!(
        catalog.optional_for(&package("atomicparsley")),
        [package("yt-dlp")]
    );
    assert_eq!(
        catalog.optional_for(&package("leftover")),
        Vec::<PackageName>::new()
    );
}

#[test]
fn ranked_packages_go_by_name_then_by_description() {
    let catalog = catalog();
    let needle = crate::features::search::Needle::new("gimp");
    let ranked: Vec<(Rank, &str)> = catalog
        .ranked(&needle)
        .map(|(rank, entry)| (rank, entry.name.as_str()))
        .collect();

    assert_eq!(ranked, [(Rank::Exact, "gimp")]);

    let about = crate::features::search::Needle::new("about gegl");
    let by_text: Vec<Rank> = catalog.ranked(&about).map(|(rank, _)| rank).collect();
    assert_eq!(by_text, [Rank::InText]);
}

#[test]
fn a_search_lists_the_closest_name_first() {
    let catalog = Catalog::new(PackageIndex {
        entries: vec![
            offered("botsay", "Like cowsay"),
            offered("cowsay", "A talking cow"),
            offered("cowsay-extra", "More cows"),
            offered("xcowsay", "A cow on the desktop"),
        ],
        ..PackageIndex::default()
    });

    let names = |search: &str| -> Vec<String> {
        let view = catalog.view(Filter::All, search, &BTreeSet::new());
        let entries = catalog.entries();
        let name = |place: &usize| entries[*place].name.to_string();
        view.rows.iter().map(name).collect()
    };

    assert_eq!(
        names("cowsay"),
        ["cowsay", "cowsay-extra", "xcowsay", "botsay"]
    );
    assert_eq!(names(""), ["botsay", "cowsay", "cowsay-extra", "xcowsay"]);
}

//! A refused click says why in its row, where the pointer is.

use std::sync::Arc;

use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::ChangeSet;
use toolbox_core::testing::features::packages::node;
use toolbox_plan::{EntryId, PackageName, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::packages::{InstallReason, PackageGraph};
use toolbox_state::parts::InstalledPackages;

use super::{Plain, TogglePage, catalogs};
use crate::catalogs::CatalogId;
use crate::command::AppCommand;
use crate::page_service::PageService as _;
use crate::testing::{PageFixture, PageState};
use crate::toggle_pages::TogglePages;

const TITLE: &str = "Performance tweaks";

/// Performance tweaks alone pulled in `efibootmgr`, which the system keeps.
fn refusing() -> Snapshot {
    let names = ["performance-tweaks", "efibootmgr"].map(|name| PackageName::new(name).unwrap());

    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(names.into()));
    snapshot.insert(PackageGraph(vec![
        node(
            "performance-tweaks",
            InstallReason::Explicit,
            &["efibootmgr"],
        ),
        node("efibootmgr", InstallReason::Dependency, &[]),
    ]));
    snapshot
}

fn switch(harness: &Harness<'static, PageState<Plain>>) -> Rect {
    harness.get_by_role_and_label(Role::CheckBox, TITLE).rect()
}

#[test]
fn a_refused_switch_stays_where_it_is_and_its_row_says_why() {
    let page = TogglePage::new(
        CatalogId::Settings,
        "page-system-settings",
        "page-system-settings-subtitle",
    );

    let snapshot = refusing();
    let mut pages = TogglePages::new(Arc::new(catalogs()), egui::Context::default());
    let _refused = pages.handle(
        &AppCommand::ToggleEntry {
            catalog: CatalogId::Settings,
            entry: EntryId::new("performance-tweaks").unwrap(),
            wish: Toggle::Off,
        },
        &ChangeSet::default(),
        &snapshot,
    );

    let mut harness = PageFixture {
        catalogs: catalogs(),
        ..PageFixture::with_snapshot(snapshot)
    }
    .harness(Plain(page));

    harness.run();
    let before = switch(&harness);

    harness.state_mut().fixture.services.toggle_pages = pages;
    harness.run();

    let why = harness.get_by_label_contains("efibootmgr").rect();
    let row = harness
        .get_by(|node| {
            node.role() == Role::ListItem
                && node.label().is_some_and(|name| name.starts_with(TITLE))
        })
        .rect();

    assert!(row.contains_rect(why), "{why:?} is not in the row {row:?}");
    assert_eq!(switch(&harness), before);
    harness.snapshot("toggles/refused_dark");
}

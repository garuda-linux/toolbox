//! A failed first read of the system: a banner above the rows, which stay.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::{Plain, catalogs};
use crate::catalogs::CatalogId;
use crate::command::{AppCommand, Command};
use crate::pages::toggles::TogglePage;
use crate::snapshot::SnapshotRead;
use crate::testing::{PageFixture, PageState};

const FAILED: &str = "The system could not be read";

type Shown = Harness<'static, PageState<Plain>>;

fn page(catalog: CatalogId, read: SnapshotRead) -> Shown {
    let page = TogglePage::new(catalog, "page-gaming", "page-gaming-subtitle");
    let mut harness = PageFixture {
        catalogs: catalogs(),
        probed: false,
        snapshot_read: read,
        ..PageFixture::default()
    }
    .harness(Plain(page));

    harness.run();
    harness
}

fn read_as(harness: &mut Shown, read: SnapshotRead) {
    harness.state_mut().fixture.snapshot_read = read;
    harness.run();
}

fn pipewire(harness: &Shown) -> egui_kittest::Node<'_> {
    harness
        .query_all_by_role(Role::ListItem)
        .find(|row| {
            row.accesskit_node()
                .label()
                .is_some_and(|label| label.starts_with("PipeWire"))
        })
        .expect("the PipeWire row")
}

#[test]
fn a_failed_first_read_shows_a_banner_above_the_rows() {
    let harness = page(CatalogId::Components, SnapshotRead::FirstFailed);

    let banner = harness.get_by_label(FAILED).rect();
    assert!(pipewire(&harness).rect().top() > banner.bottom());
}

#[test]
fn read_again_on_the_banner_reads_the_system() {
    let mut harness = page(CatalogId::Gaming, SnapshotRead::FirstFailed);

    harness
        .get_by_role_and_label(Role::Button, "Read Again")
        .click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(AppCommand::ReadSystem)]
    );
}

#[test]
fn a_good_read_takes_the_banner_away() {
    let mut harness = page(CatalogId::Gaming, SnapshotRead::FirstFailed);

    read_as(&mut harness, SnapshotRead::Idle);

    assert!(harness.query_by_label(FAILED).is_none());
}

/// The banner shifts no id below it, so a focused row keeps the focus as
/// it comes and goes.
#[test]
fn a_focused_row_keeps_the_focus_as_the_banner_comes_and_goes() {
    let mut harness = page(CatalogId::Components, SnapshotRead::Idle);
    pipewire(&harness).focus();
    harness.run();
    assert!(pipewire(&harness).is_focused());

    read_as(&mut harness, SnapshotRead::FirstFailed);
    assert!(harness.query_by_label(FAILED).is_some());
    assert!(pipewire(&harness).is_focused(), "as the banner came");

    read_as(&mut harness, SnapshotRead::Idle);
    assert!(harness.query_by_label(FAILED).is_none());
    assert!(pipewire(&harness).is_focused(), "as the banner went");
}

#[test]
fn a_focused_search_keeps_the_focus_as_the_banner_comes() {
    let mut harness = page(CatalogId::Components, SnapshotRead::Idle);
    harness
        .get_by_role_and_label(Role::TextInput, "Search this page")
        .focus();
    harness.run();

    read_as(&mut harness, SnapshotRead::FirstFailed);

    assert!(
        harness
            .get_by_role_and_label(Role::TextInput, "Search this page")
            .is_focused()
    );
}

#[test]
fn a_toggle_page_with_the_banner() {
    let mut harness = page(CatalogId::Gaming, SnapshotRead::FirstFailed);
    harness.snapshot("gaming/read_failed_dark");
}

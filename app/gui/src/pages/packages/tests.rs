mod columns;
mod dots;
mod escape;
mod gaps;
mod optional;
mod remove;
mod unread;
mod view;

use std::collections::BTreeSet;
use std::sync::Arc;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::domains::Packages as PackagesDomain;
use toolbox_core::features::packages::list::{Catalog, Filter};
use toolbox_core::testing::Queue as _;
use toolbox_core::testing::features::packages::node;
use toolbox_gui_kit::testing::{press_until, tab_into};
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::packages::{
    IndexEntry, InstallReason, Installed, InstalledDetails, Origin, PackageDetails, PackageIndex,
};
use toolbox_state::parts::{InstalledPackages, SyncPackages, UnreadRepositories};

use super::{PackagesPage, row};
use crate::command::{Command, PackagesCommand};
use crate::packages::{Details, Packages};
use crate::page_service::Services;
use crate::pages::Titled;
use crate::read::Read;
use crate::testing::{
    PageFixture, assert_header, assert_rows_hold_their_content, assert_text_beside_picture,
    body_font, failure_read_again_sends, measured, picture_beside, rect_of,
};

pub(super) fn name(text: &str) -> PackageName {
    PackageName::new(text).unwrap()
}

/// Opens the details of `package` by clicking its row, where its buttons are.
pub(super) fn open_row<S>(harness: &mut Harness<'static, S>, package: &str) {
    harness
        .get_by_role_and_label(Role::ListItem, package)
        .click();
    harness.run();
}

pub(super) fn entry(text: &str, installed: Option<InstallReason>, origin: Origin) -> IndexEntry {
    IndexEntry {
        name: name(text),
        description: toolbox_text::plain(&format!("About {text}")),
        version: "1.0-1".to_owned(),
        origin,
        size: 4 * 1024 * 1024,
        installed: installed.map(|reason| Installed {
            version: "1.0-1".to_owned(),
            reason,
        }),
    }
}

/// gimp with its dependency gegl, a leftover dependency, paru from
/// outside the repositories and inkscape on offer.
pub(super) fn catalog() -> Arc<Catalog> {
    let extra = || Origin::Repository("extra".to_owned());
    Arc::new(Catalog::new(PackageIndex {
        unread: UnreadRepositories::default(),
        entries: vec![
            entry("gegl", Some(InstallReason::Dependency), extra()),
            entry("gimp", Some(InstallReason::Explicit), extra()),
            entry("inkscape", None, extra()),
            entry("leftover", Some(InstallReason::Dependency), extra()),
            entry("paru", Some(InstallReason::Explicit), Origin::Foreign),
        ],
        local: vec![
            node("gegl", InstallReason::Dependency, &[]),
            node("gimp", InstallReason::Explicit, &["gegl"]),
            node("leftover", InstallReason::Dependency, &[]),
            node("paru", InstallReason::Explicit, &[]),
        ],
    }))
}

pub(super) fn gimp_details() -> Details {
    Details {
        package: name("gimp"),
        info: Read::Known(Some(PackageDetails {
            name: name("gimp"),
            description: toolbox_text::plain("About gimp"),
            version: "1.0-1".to_owned(),
            origin: Origin::Repository("extra".to_owned()),
            size: 4 * 1024 * 1024,
            url: Some(toolbox_text::plain("https://www.gimp.org/")),
            licenses: vec![toolbox_text::plain("GPL-3.0-or-later")],
            groups: Vec::new(),
            depends: vec!["gegl>=0.4".to_owned()],
            optional: Vec::new(),
            required_by: Vec::new(),
            provides: Vec::new(),
            conflicts: Vec::new(),
            replaces: Vec::new(),
            installed: Some(InstalledDetails {
                version: "1.0-1".to_owned(),
                reason: InstallReason::Explicit,
                date: Some(jiff::Timestamp::constant(1_700_000_000, 0)),
                files: vec![toolbox_text::plain("/usr/bin/gimp")],
            }),
        })),
        history: Read::Known(Vec::new()),
    }
}

/// The page on the chip that lists the dependencies too.
fn installed_page() -> PackagesPage {
    PackagesPage {
        filter: Filter::Installed,
        ..PackagesPage::default()
    }
}

pub(super) fn fixture(details: Option<Details>) -> PageFixture {
    fixture_with(catalog(), details)
}

pub(super) fn fixture_with(catalog: Arc<Catalog>, details: Option<Details>) -> PageFixture {
    let mut snapshot = Snapshot::default();
    let installed = ["gegl", "gimp", "leftover", "paru"].map(name);
    snapshot.insert(InstalledPackages(BTreeSet::from(installed)));
    let offered = ["gegl", "gimp", "inkscape", "leftover"].map(name);
    snapshot.insert(SyncPackages(BTreeSet::from(offered)));

    PageFixture {
        services: Services {
            packages: Packages::showing(Read::Known(catalog), details),
            ..Services::default()
        },
        ..PageFixture::with_snapshot(snapshot)
    }
}

#[test]
fn the_installed_chip_lists_the_installed_packages_with_their_tags() {
    let mut harness = fixture(None).harness(installed_page());
    harness.run();

    for package in ["gegl", "gimp", "leftover", "paru"] {
        assert!(listed(&harness, package), "{package}");
    }

    assert!(!listed(&harness, "inkscape"));
    assert!(harness.query_by_label("Not from a repository").is_some());
    assert_eq!(harness.query_all_by_label("Dependency").count(), 2);
}

#[test]
fn the_orphans_chip_shows_what_nothing_needs() {
    let page = PackagesPage {
        filter: Filter::Orphans,
        ..PackagesPage::default()
    };

    let mut harness = fixture(None).harness(page);

    harness.run();

    assert!(listed(&harness, "leftover"));
    assert!(!listed(&harness, "gegl"));
}

#[test]
fn install_queues_an_offered_package() {
    let page = PackagesPage {
        filter: Filter::All,
        search: "inkscape".to_owned(),
        ..PackagesPage::default()
    };

    let mut harness = fixture(None).harness(page);

    harness.run();

    open_row(&mut harness, "inkscape");
    harness.get_by_label("Install inkscape").click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [
            Command::from(PackagesCommand::Show(name("inkscape"))),
            Command::from(PackagesCommand::Toggle {
                package: name("inkscape"),
                wish: Toggle::On,
            })
        ]
    );
}

#[test]
fn remove_asks_first_and_names_what_goes_along() {
    let mut harness = fixture(None).harness(installed_page());
    harness.run();

    open_row(&mut harness, "gimp");
    harness.get_by_label("Remove… gimp").click();
    harness.run();
    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(PackagesCommand::Show(name("gimp")))],
        "nothing queued before the question is answered"
    );
    let along = "1 package that nothing else needs is removed with it:";
    let said = harness.query_by_role_and_label(Role::Label, along);
    assert!(said.is_some());

    harness
        .get_by_role_and_label(Role::Button, "Queue Removal")
        .click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(PackagesCommand::Toggle {
            package: name("gimp"),
            wish: Toggle::Off,
        })]
    );
}

#[test]
fn a_queued_wish_is_taken_back_from_its_row() {
    let mut fixture = fixture(None);
    let snapshot = Arc::clone(&fixture.snapshot);
    fixture
        .changes
        .want::<PackagesDomain>(name("paru"), Toggle::Off, &snapshot);
    let mut harness = fixture.harness(installed_page());
    harness.run();

    assert!(harness.query_by_label("Queued: remove").is_some());
    open_row(&mut harness, "paru");
    harness.get_by_label("Unqueue paru").click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [
            Command::from(PackagesCommand::Show(name("paru"))),
            Command::from(PackagesCommand::Toggle {
                package: name("paru"),
                wish: Toggle::On,
            }),
        ]
    );
}

#[test]
fn space_on_a_row_opens_its_details_and_escape_goes_back() {
    let mut harness = fixture(Some(gimp_details())).harness(installed_page());
    harness.run();

    assert!(tab_into(&mut harness, Role::ListItem));
    assert!(press_until(
        &mut harness,
        Key::ArrowDown,
        Role::ListItem,
        "gimp"
    ));
    harness.key_press(Key::Space);
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(PackagesCommand::Show(name("gimp")))]
    );
    assert!(harness.query_by_label("https://www.gimp.org/").is_some());
    assert!(harness.query_by_label("Installed explicitly").is_some());

    harness.key_press(Key::Escape);
    harness.run();
    harness.run();

    assert_eq!(harness.state().page.open, None);
    assert!(listed(&harness, "leftover"));
}

fn indexed(index: Read<Arc<Catalog>>) -> PageFixture {
    PageFixture {
        services: Services {
            packages: Packages::showing(index, None),
            ..Services::default()
        },
        ..PageFixture::default()
    }
}

#[test]
fn an_unreadable_index_offers_to_read_again() {
    assert_eq!(
        failure_read_again_sends(indexed(Read::Failed), PackagesPage::default()),
        [Command::from(PackagesCommand::Refresh)]
    );
}

#[test]
fn before_the_index_is_read_placeholder_rows_wait_under_resting_chips() {
    let mut harness = indexed(Read::Loading).harness(installed_page());
    harness.run();

    let name = "Reading the package lists…";
    assert!(
        harness
            .query_by_role_and_label(Role::ProgressIndicator, name)
            .is_some()
    );
    let chips: Vec<_> = harness
        .query_all_by_role_and_label(Role::Button, "Installed")
        .collect();

    assert!(!chips.is_empty());
    assert!(chips.iter().all(|chip| chip.accesskit_node().is_disabled()));
}

#[test]
fn the_toolbar_sits_under_the_header() {
    let mut harness = fixture(None).harness(installed_page());
    harness.run();

    let search = rect_of(&harness, Role::TextInput, "Search packages");
    let texts = Titled {
        title: "Packages",
        detail: "The packages of the repositories and every installed one. Installs and removals wait in the queue until you apply them.",
    };

    assert_header(&harness, texts, None, Some(search));
}

#[test]
fn a_larger_desktop_font_makes_taller_rows_that_cut_no_text() {
    let mut harness = fixture(None).harness(installed_page());
    body_font(&harness.ctx, 20.0);
    harness.run();

    assert_rows_hold_their_content(&harness, measured(20.0, |ui| row::height(ui, false)));
}

pub(super) fn listed<S>(harness: &Harness<'_, S>, package: &str) -> bool {
    harness
        .query_by_role_and_label(Role::ListItem, package)
        .is_some()
}

#[test]
fn a_rows_name_and_description_start_one_picture_gap_right_of_its_tile() {
    let mut harness = fixture(None).harness(installed_page());
    harness.run();

    let picture = picture_beside(&harness, "gimp");
    assert_text_beside_picture(
        &harness,
        picture,
        Titled {
            title: "gimp",
            detail: "About gimp",
        },
        "gimp",
    );
}
